//! D079 Carrot Museum: playable through round 8; at the end of rounds
//! 8, 10 and 12 gain 1 stone per vegetable field still growing vegetables
//! and 1 wood per vegetable in the owner's supply.
//!
//! Spec: data/bga-card-specs/D079.json (cost wood 1 / clay 2, 2 points,
//! prerequisite "by round 8"). Test contract:
//! data/bga-card-tests/D079.json (`D079-normal`, `D079-not-triggered`).
//!
//! Field counting follows docs/rule-decisions.md: a farm field counts
//! while a vegetable remains on it (several vegetables still count once),
//! and a card identified as a field counts only up to its declared field
//! count, however many slots are sown.
use agricola_re_ai::card_field::{
    register_card_field, resow_card_field_free, CardFieldCrop, CardFieldSpec,
};
use agricola_re_ai::cards::{
    can_play, card_set_for_game, verified_band_d_cards, CardEffect, CardKind, CardRequirement,
    PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Crop, Game, Good, Player, Space, Tile};

/// A 3-player game whose set carries D079 (already part of the default
/// registry's band pool; the injection dedupes) with only D079 in front of
/// player 0, so the round-end delta is attributable to it alone.
fn setup_game(seed: u64) -> Game {
    let mut set = card_set_for_game(3, true);
    assert!(
        set.definition("D079").is_some(),
        "D079 must join the default registry band pool"
    );
    let existing: std::collections::HashSet<String> =
        set.definitions.iter().map(|c| c.id.clone()).collect();
    set.definitions.extend(
        verified_band_d_cards()
            .into_iter()
            .filter(|c| c.id == "D079" && !existing.contains(&c.id)),
    );
    let mut game = Game::with_cards(
        Config {
            players: 3,
            seed,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("game setup");
    for hand in game.cards.hands.iter_mut() {
        hand.retain(|c| c != "D079");
    }
    game.cards.undealt.retain(|c| c != "D079");
    game.public.players[0].played_cards.push("D079".to_string());
    game
}

/// Give player 0 two farm vegetable fields (one holding 2 vegetables), one
/// grain field and one empty plowed field, plus 3 vegetables in supply.
/// Player 1 mirrors a smaller vegetable position to prove owner-only pay.
fn seed_vegetable_position(game: &mut Game) {
    let owner = &mut game.public.players[0];
    owner.farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };
    owner.farm[3].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    owner.farm[4].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 3,
    };
    owner.farm[5].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    owner.supply.vegetable = 3;
    owner.supply.stone = 0;
    owner.supply.wood = 0;

    let rival = &mut game.public.players[1];
    rival.farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    rival.supply.vegetable = 5;
    rival.supply.stone = 0;
    rival.supply.wood = 0;
}

/// Printed identity (cost/points/play window) and 2-4 player pool presence.
#[test]
fn d079_definition_cost_points_and_play_window() {
    for players in 2..=4 {
        let set = card_set_for_game(players, true);
        let def = set
            .definition("D079")
            .unwrap_or_else(|| panic!("D079 must join the {players}-player pool"));
        assert_eq!(def.kind, CardKind::MinorImprovement);
        assert_eq!(def.cost, vec![(Good::Wood, 1), (Good::Clay, 2)]);
        assert_eq!(def.points, 2);
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);
        assert!(
            def.effects.iter().any(|effect| matches!(
                effect,
                CardEffect::Prerequisite {
                    rule: CardRequirement::RoundIn(filter),
                } if filter.rounds == (1..=8).collect::<Vec<u8>>()
            )),
            "prerequisite must be playable through round 8 only"
        );
        assert!(
            def.effects.iter().any(|effect| matches!(
                effect,
                CardEffect::RoundEndGainFromVegetables { rounds }
                if rounds.rounds == vec![8, 10, 12]
            )),
            "the scaled gain must list exactly rounds 8, 10 and 12"
        );

        let mut player = Player::new(0, 0);
        player.supply.wood = 5;
        player.supply.clay = 5;
        for round in 1..=14 {
            assert_eq!(
                can_play(&set, def, &player, round, 0),
                round <= 8,
                "round {round} playability mismatch ({players} players)"
            );
        }
    }
}

/// Contract case D079-normal: round 8, 2 vegetable fields, 3 vegetables in
/// supply -> +2 stone and +3 wood, owner only.
#[test]
fn d079_normal_round8_scales_by_fields_and_supply() {
    let mut game = setup_game(220308);
    seed_vegetable_position(&mut game);
    game.public.round = 8;

    game.dispatch_round_end().expect("round end");

    let owner = &game.public.players[0];
    assert_eq!(owner.supply.stone, 2, "one stone per vegetable field");
    assert_eq!(owner.supply.wood, 3, "one wood per supply vegetable");
    assert_eq!(
        owner.supply.vegetable, 3,
        "the gain does not spend vegetables"
    );
    let rival = &game.public.players[1];
    assert_eq!(rival.supply.stone, 0, "non-owners gain no stone");
    assert_eq!(rival.supply.wood, 0, "non-owners gain no wood");
}

/// Contract case D079-not-triggered plus the declared-field cap: only the
/// ends of rounds 8, 10 and 12 pay, and a card field sown in two slots but
/// declared as one field still counts once (farm fields: 2).
#[test]
fn d079_not_triggered_outside_rounds_8_10_12() {
    let mut game = setup_game(220309);
    seed_vegetable_position(&mut game);
    let mut spec = CardFieldSpec::standard("D079-fixture-field");
    spec.plants_as_fields = 2;
    register_card_field(&mut game.public.players[0], spec).unwrap();
    for slot in [0, 1] {
        resow_card_field_free(
            &mut game.public.players[0],
            "D079-fixture-field",
            slot,
            CardFieldCrop::Vegetable,
        )
        .unwrap();
    }

    for round in [8u8, 10, 12] {
        game.public.round = round;
        game.public.players[0].supply.stone = 0;
        game.public.players[0].supply.wood = 0;
        game.dispatch_round_end().expect("round end");
        let owner = &game.public.players[0];
        assert_eq!(
            owner.supply.stone, 3,
            "round {round}: 2 farm fields + 1 declared card field"
        );
        assert_eq!(owner.supply.wood, 3, "round {round}: supply vegetables");
    }

    for round in [7u8, 9, 11, 13] {
        game.public.round = round;
        game.public.players[0].supply.stone = 0;
        game.public.players[0].supply.wood = 0;
        game.dispatch_round_end().expect("round end");
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.stone, 0, "round {round} must not pay stone");
        assert_eq!(owner.supply.wood, 0, "round {round} must not pay wood");
    }
}

/// A game with D079 in seat 0's hand (2 players, seat 0 starts).
fn start_with_d079_in_hand() -> Game {
    let cards = card_set_for_game(2, true);
    assert!(
        cards.definition("D079").is_some(),
        "D079 must join the 2-player pool"
    );
    let mut hands = vec![vec!["D079".to_owned()], Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut source = cards
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "D079");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = usize::from(seat == 0 && kind == CardKind::MinorImprovement);
            hand.extend(source.by_ref().take(7 - reserved).map(|c| c.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        cards,
        hands,
        0,
    )
    .unwrap()
}

fn play_d079() -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "D079".into(),
        },
    }
}

/// Real move path: playing D079 in round 8 pays the printed cost once and
/// grants nothing immediately (the scaled gain is round-end only), and
/// the round-9 play is rejected without touching the state. (No save/load
/// round trip here: `load_json` replays the logged actions and hashes must
/// match, which a directly mutated fixture cannot satisfy; the generic
/// save/load suites cover serialization.)
#[test]
fn d079_real_play_pays_cost_once_and_round9_is_rejected() {
    let mut game = start_with_d079_in_hand();
    game.public.round = 8;
    {
        let owner = &mut game.public.players[0];
        owner.farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        owner.supply.wood = 3;
        owner.supply.clay = 2;
        owner.supply.vegetable = 2;
        owner.supply.stone = 0;
    }

    game.apply(play_d079()).expect("D079 playable in round 8");

    let owner = &game.public.players[0];
    assert_eq!(owner.supply.wood, 2, "the 1-wood cost is paid once");
    assert_eq!(owner.supply.clay, 0, "the 2-clay cost is paid once");
    assert_eq!(owner.supply.stone, 0, "no stone is granted on play");
    assert_eq!(
        owner.supply.vegetable, 2,
        "vegetables are untouched on play"
    );
    assert!(owner.played_cards.iter().any(|id| id == "D079"));
    assert!(!game.cards.hands[0].iter().any(|id| id == "D079"));

    // Round 9 is past the printed window: the play fails atomically.
    let mut late = start_with_d079_in_hand();
    late.public.round = 9;
    late.public.players[0].supply.wood = 3;
    late.public.players[0].supply.clay = 2;
    let before = late.state_hash();
    assert!(late.apply(play_d079()).is_err(), "round 9 must reject D079");
    assert_eq!(late.state_hash(), before);
}
