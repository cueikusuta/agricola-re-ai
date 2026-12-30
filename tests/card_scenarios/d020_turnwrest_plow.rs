//! D020 折り返し鋤 (Turnwrest Plow) scenario tests.
//!
//! Tests the corrected implementation (Issue #2368) with:
//! - Cost: 3 Wood (matches printed card, BGA, and data/bga-card-specs/D020.json)
//! - Prerequisite: 2 Occupations
//! - On play: place 2 field tiles on this card
//! - Each time the owner uses Farmland or Cultivation: may plow up to 2 additional
//!   fields from the field tiles on this card (tiles are consumed)

use super::harness::Scenario;
use agricola_re_ai::engine::Detail;
use agricola_re_ai::model::{Good, RoundCard, Space};

/// Field tiles currently parked on `player`'s D020. `OnPlayPlaceFieldTilesOnCard`
/// keeps them in the card-accumulation ledger as the card's `Good::Food` counter.
fn tiles_on_card(s: &Scenario, player: usize) -> Option<u32> {
    s.game
        .public
        .card_accumulations
        .get(&player)
        .and_then(|by_card| by_card.get("D020"))
        .and_then(|by_good| by_good.get(&Good::Food))
        .copied()
}

/// D020-normal: playing the card stores 2 field tiles on it and costs 3 Wood.
#[test]
fn d020_play_stores_two_field_tiles_on_the_card_and_costs_three_wood() {
    let mut s = Scenario::new(2);
    // 2 played occupations satisfy the prerequisite.
    s.add_played_occupations(0, 2, &["D020"]);
    s.give_hand_card(0, "D020");
    s.set_good(0, Good::Wood, 3);

    s.play_minor("D020")
        .expect("D020 must be playable with 2 occupations and 3 wood");

    assert_eq!(
        s.good(0, Good::Wood),
        0,
        "the printed cost of 3 wood is deducted"
    );
    assert_eq!(
        tiles_on_card(&s, 0),
        Some(2),
        "two field tiles are stored on the card"
    );
    assert_eq!(
        s.player(0).fields(),
        0,
        "no field reaches the farm at play time"
    );
}

/// D020 prerequisite: the card requires 2 occupations. Play is rejected with <2.
#[test]
fn d020_rejects_play_with_fewer_than_two_occupations() {
    let mut s = Scenario::new(2);
    // Only 1 occupation - should fail prerequisite.
    s.add_played_occupations(0, 1, &["D020"]);
    s.give_hand_card(0, "D020");
    s.set_good(0, Good::Wood, 3);

    let err = s
        .play_minor("D020")
        .expect_err("D020 must require 2 occupations");
    assert!(
        err.contains("prerequisite") || err.contains("occupation"),
        "error should mention prerequisite/occupation: {err}"
    );

    // With 2 occupations, play succeeds.
    let mut s2 = Scenario::new(2);
    s2.add_played_occupations(0, 2, &["D020"]);
    s2.give_hand_card(0, "D020");
    s2.set_good(0, Good::Wood, 3);
    s2.play_minor("D020")
        .expect("D020 must be playable with 2 occupations");
    assert_eq!(tiles_on_card(&s2, 0), Some(2));
}

/// D020 main effect: after the card is played, the owner's Farmland use
/// consumes the parked field tiles (up to `max` = 2 per use) and plows
/// additional fields on the farmyard.
#[test]
fn d020_owner_farmland_use_consumes_tiles_and_plows_extra_fields() {
    let mut s = Scenario::new(2);
    s.add_played_occupations(0, 2, &["D020"]);
    s.give_hand_card(0, "D020");
    s.set_good(0, Good::Wood, 3);
    s.play_minor("D020").expect("D020 must be playable");
    assert_eq!(tiles_on_card(&s, 0), Some(2));

    // P1 passes through Day Laborer, then the owner (P0) plows on Farmland.
    s.game.public.active_player = 1;
    s.must_apply(Space::DayLaborer, Detail::None);
    s.game.public.active_player = 0;
    s.must_apply(Space::Farmland, Detail::Plow { cell: 1 });

    // The Farmland use consumes min(2 tiles, max 2) from the card.
    // The ledger drops a zeroed counter entry entirely (`set_card_counter`
    // removes zero entries), so the lookup is None, not Some(0).
    assert_eq!(
        tiles_on_card(&s, 0),
        None,
        "the Farmland use consumes both field tiles from the card"
    );
    // Base Farmland plow + up to 2 extra from card = 3 fields total.
    // But the farm starts with 0 fields, so first plow must be adjacent to... nothing.
    // The first plow can be anywhere. The extra plows must be adjacent to existing fields.
    // With 2 extra plows available and valid adjacent sites, we expect 3 fields total.
    assert_eq!(
        s.player(0).fields(),
        3,
        "base Farmland field + 2 extra from D020 = 3 fields"
    );
}

/// D020 Cultivation use also consumes tiles and plows extra fields.
#[test]
fn d020_owner_cultivation_use_consumes_tiles_and_plows_extra_fields() {
    let mut s = Scenario::new(2);
    // Reveal Cultivation round card so it's available.
    s.reveal_round_card(RoundCard::Cultivation);
    s.add_played_occupations(0, 2, &["D020"]);
    s.give_hand_card(0, "D020");
    s.set_good(0, Good::Wood, 3);
    s.play_minor("D020").expect("D020 must be playable");
    assert_eq!(tiles_on_card(&s, 0), Some(2));

    // P1 passes through Day Laborer, then the owner (P0) plows on Cultivation.
    s.game.public.active_player = 1;
    s.must_apply(Space::DayLaborer, Detail::None);
    s.game.public.active_player = 0;
    s.must_apply(
        Space::Cultivation,
        Detail::Cultivate {
            plow: Some(1),
            plantings: vec![],
        },
    );

    assert_eq!(
        tiles_on_card(&s, 0),
        None,
        "the Cultivation use consumes both field tiles from the card"
    );
    assert_eq!(
        s.player(0).fields(),
        3,
        "base Cultivation field + 2 extra from D020 = 3 fields"
    );
}

/// D020 tiles are only consumed when the OWNER uses Farmland/Cultivation.
/// Another player's use leaves the owner's tiles alone.
#[test]
fn d020_tiles_stay_when_opponent_uses_farmland_or_cultivation() {
    let mut s = Scenario::new(2);
    s.reveal_round_card(RoundCard::Cultivation);
    s.add_played_occupations(0, 2, &["D020"]);
    s.give_hand_card(0, "D020");
    s.set_good(0, Good::Wood, 3);
    s.play_minor("D020").expect("D020 must be playable");

    // Opponent (P1) uses Farmland - should not consume P0's tiles.
    s.game.public.active_player = 1;
    s.must_apply(Space::Farmland, Detail::Plow { cell: 1 });
    assert_eq!(
        tiles_on_card(&s, 0),
        Some(2),
        "P1's Farmland use does not consume P0's tiles"
    );
    assert_eq!(s.player(1).fields(), 1, "P1 plows their own base field");
    assert_eq!(
        s.player(0).fields(),
        0,
        "P0 gains no field from P1's action"
    );

    // Opponent (P1) uses Cultivation - should not consume P0's tiles.
    s.game.public.active_player = 0;
    s.must_apply(Space::DayLaborer, Detail::None); // P0 passes
    s.game.public.active_player = 1;
    s.must_apply(
        Space::Cultivation,
        Detail::Cultivate {
            plow: Some(2),
            plantings: vec![],
        },
    );
    assert_eq!(
        tiles_on_card(&s, 0),
        Some(2),
        "P1's Cultivation use does not consume P0's tiles"
    );
    assert_eq!(s.player(1).fields(), 2, "P1 plows another field");
    assert_eq!(s.player(0).fields(), 0, "P0 still gains no field");
}

/// D020 tiles are only consumed on Farmland/Cultivation, not on other spaces.
#[test]
fn d020_tiles_stay_when_owner_uses_non_plow_space() {
    let mut s = Scenario::new(2);
    s.add_played_occupations(0, 2, &["D020"]);
    s.give_hand_card(0, "D020");
    s.set_good(0, Good::Wood, 3);
    s.play_minor("D020").expect("D020 must be playable");

    // Owner uses Fishing - should not consume tiles.
    s.must_apply(Space::DayLaborer, Detail::None); // P1 passes
    s.must_apply(Space::Fishing, Detail::None); // P0 uses Fishing
    assert_eq!(
        tiles_on_card(&s, 0),
        Some(2),
        "owner's Fishing use does not consume tiles"
    );
    assert_eq!(s.player(0).fields(), 0, "owner gains no field from Fishing");
}

/// D020 partial consumption: if only 1 tile remains, only 1 extra field is plowed.
#[test]
fn d020_partial_consumption_when_only_one_tile_remains() {
    let mut s = Scenario::new(2);
    s.reveal_round_card(RoundCard::Cultivation);
    s.add_played_occupations(0, 2, &["D020"]);
    s.give_hand_card(0, "D020");
    s.set_good(0, Good::Wood, 3);
    s.play_minor("D020").expect("D020 must be playable");
    assert_eq!(tiles_on_card(&s, 0), Some(2));

    // First Farmland use: consume 2 tiles, plow 3 fields total (1 base + 2 extra).
    s.game.public.active_player = 1;
    s.must_apply(Space::DayLaborer, Detail::None);
    s.game.public.active_player = 0;
    s.must_apply(Space::Farmland, Detail::Plow { cell: 1 });
    assert_eq!(tiles_on_card(&s, 0), None);
    assert_eq!(s.player(0).fields(), 3);

    // Tiles are exhausted, so second Farmland use only plows base field.
    // Need to finish the round and start a new one for Farmland to be available again.
    s.finish_round();
    // Farmland is a base space, available every round.
    s.game.public.active_player = 1;
    s.must_apply(Space::DayLaborer, Detail::None);
    s.game.public.active_player = 0;
    s.must_apply(Space::Farmland, Detail::Plow { cell: 4 });
    assert_eq!(tiles_on_card(&s, 0), None);
    assert_eq!(
        s.player(0).fields(),
        4,
        "second Farmland use only plows base field (no tiles left)"
    );
}

#[test]
fn d020_real_late_farm_keeps_the_tile_without_a_legal_site() {
    use agricola_re_ai::cards::{card_set_for_game, CardKind};
    use agricola_re_ai::engine::Action;
    use agricola_re_ai::model::{Config, Game};

    let set = card_set_for_game(2, true);
    let featured = ["A111", "B121", "D020"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = if seat == 0 {
                if kind == CardKind::Occupation {
                    2
                } else {
                    1
                }
            } else {
                0
            };
            hand.extend(deck.by_ref().take(7 - reserved).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 20,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        assert!(game.legal_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    // Fill eleven actual fields using one standard Farmland action per
    // round; obtain D020's prerequisites and wood through normal work.
    for round in 1..=11 {
        assert_eq!(game.public.round, round);
        if round == 11 {
            // In the third branch, three empty sites remain: the ordinary
            // field and both of D020's extra tiles must all be constructed.
            let mut two = game.clone();
            work(
                &mut two,
                0,
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "D020".into(),
                },
            );
            assert_eq!(two.public.card_accumulations[&0]["D020"][&Good::Food], 2);
            work(&mut two, 1, Space::ClayPit, Detail::None);
            let cell = two.detail_hints(Space::Farmland).plow_cells[0];
            work(&mut two, 0, Space::Farmland, Detail::Plow { cell });
            assert_eq!(two.public.players[0].farm_fields(), 13);
            assert!(two
                .public
                .card_accumulations
                .get(&0)
                .is_none_or(|cards| !cards.contains_key("D020")));
            let saved = two.save_json().unwrap();
            assert_eq!(Game::load_json(&saved).unwrap().public, two.public);
        }
        match round {
            1 | 2 => work(
                &mut game,
                0,
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: if round == 1 { "A111" } else { "B121" }.into(),
                },
            ),
            3 => work(&mut game, 0, Space::Forest, Detail::None),
            _ => work(&mut game, 0, Space::Fishing, Detail::None),
        }
        work(&mut game, 1, Space::ClayPit, Detail::None);
        let cell = game.detail_hints(Space::Farmland).plow_cells[0];
        work(&mut game, 0, Space::Farmland, Detail::Plow { cell });
        work(&mut game, 1, Space::GrainSeeds, Detail::None);
        assert_eq!(game.public.players[0].farm_fields(), usize::from(round));
    }
    assert_eq!(game.public.round, 12);
    // A second genuine branch plays D020 only after the twelfth field.
    // Its next Farmland fills the last site, so neither card tile may leave.
    let mut no_room = game.clone();
    let cell = no_room.detail_hints(Space::Farmland).plow_cells[0];
    work(&mut no_room, 0, Space::Farmland, Detail::Plow { cell });
    work(&mut no_room, 1, Space::ClayPit, Detail::None);
    work(
        &mut no_room,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "D020".into(),
        },
    );
    work(&mut no_room, 1, Space::GrainSeeds, Detail::None);
    assert_eq!(no_room.public.round, 13);
    let cell = no_room.detail_hints(Space::Farmland).plow_cells[0];
    work(&mut no_room, 0, Space::Farmland, Detail::Plow { cell });
    assert_eq!(no_room.public.players[0].farm_fields(), 13);
    assert_eq!(
        no_room.public.card_accumulations[&0]["D020"][&Good::Food],
        2
    );
    assert_eq!(
        Game::load_json(&no_room.save_json().unwrap())
            .unwrap()
            .public,
        no_room.public
    );

    work(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "D020".into(),
        },
    );
    assert_eq!(game.public.card_accumulations[&0]["D020"][&Good::Food], 2);
    work(&mut game, 1, Space::ClayPit, Detail::None);
    let cell = game.detail_hints(Space::Farmland).plow_cells[0];
    work(&mut game, 0, Space::Farmland, Detail::Plow { cell });
    assert_eq!(game.public.players[0].farm_fields(), 13);
    assert_eq!(game.public.card_accumulations[&0]["D020"][&Good::Food], 1);
    let saved = game.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().public, game.public);
}

#[test]
fn d020_real_saved_field_tiles_must_match_logged_replay() {
    use agricola_re_ai::cards::{card_set_for_game, CardKind};
    use agricola_re_ai::engine::Action;
    use agricola_re_ai::model::{Config, Game};

    let set = card_set_for_game(2, true);
    let featured = ["A111", "B121", "D020"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = if seat == 0 {
                if kind == CardKind::Occupation {
                    2
                } else {
                    1
                }
            } else {
                0
            };
            hand.extend(deck.by_ref().take(7 - reserved).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 20,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        assert!(game.legal_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=2 {
        assert_eq!(game.public.round, round);
        work(
            &mut game,
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: if round == 1 { "A111" } else { "B121" }.into(),
            },
        );
        work(&mut game, 1, Space::ClayPit, Detail::None);
        let cell = game.detail_hints(Space::Farmland).plow_cells[0];
        work(&mut game, 0, Space::Farmland, Detail::Plow { cell });
        work(&mut game, 1, Space::GrainSeeds, Detail::None);
    }
    assert_eq!(game.public.round, 3);
    work(&mut game, 0, Space::Forest, Detail::None);
    work(&mut game, 1, Space::ClayPit, Detail::None);
    let wood_before = game.public.players[0].supply.wood;
    work(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "D020".into(),
        },
    );
    assert_eq!(game.public.players[0].supply.wood, wood_before - 3);
    assert_eq!(game.public.card_accumulations[&0]["D020"][&Good::Food], 2);
    let saved = game.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().public, game.public);

    // One remaining tile is valid in isolation; only the logged play
    // establishes that there must be two at this exact action boundary.
    let mut forged = game.clone();
    forged
        .public
        .card_accumulations
        .get_mut(&0)
        .unwrap()
        .get_mut("D020")
        .unwrap()
        .insert(Good::Food, 1);
    assert_eq!(forged.state_hash(), game.state_hash());
    let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
    assert!(error.contains("saved D020 field tiles"), "{error}");

    work(&mut game, 1, Space::GrainSeeds, Detail::None);
    assert_eq!(game.public.round, 4);
    let fields_before = game.public.players[0].farm_fields();
    let cell = game.detail_hints(Space::Farmland).plow_cells[0];
    work(&mut game, 0, Space::Farmland, Detail::Plow { cell });
    assert_eq!(game.public.players[0].farm_fields(), fields_before + 3);
    assert!(game
        .public
        .card_accumulations
        .get(&0)
        .is_none_or(|cards| !cards.contains_key("D020")));
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );
}
