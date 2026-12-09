//! C018 回転鋤 (Roll-Over Plow): 「いつでも、栽培中の畑が3つ以上あれば、そのうちの
//! 1つの畑の品物を全て捨てて、畑1を耕す」— the anytime free-action apply card of the
//! field-stack mechanism (Kanban t_27ddfef5).
//!
//! Contract cases (data/bga-card-tests/C018.json):
//! - C018-normal: 3 cultivated fields, one holding grain 2 → discard the whole
//!   stack (grain_removed 2) and plow 1 field (fields_plowed 1).
//! - C018-boundary: with 2 cultivated fields the effect may not be used.
//! - C018-timing-pending: the anytime free-action API is unspecified, so
//!   automatic execution stays blocked (review_status needs_resolution).
//!
//! The "any time" trigger has no vocabulary, so the definition is the dormant
//! `CardEffect::FieldClearAndPlow` (never fired by the phase scan) and the
//! executable route is the explicit, condition-checked handler
//! `agricola_re_ai::card_events::apply_field_clear_and_plow`, which reuses the
//! mechanism primitive `field_ops::clear_field` plus the engine's ordinary plow
//! vocabulary. These tests pin both halves.

use agricola_re_ai::card_events::apply_field_clear_and_plow;
use agricola_re_ai::cards::{verified_band_c_cards, CardDefinition, CardEffect, CardKind, CardSet};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Crop, Game, Player, Space, Tile};

/// Card definition helper for the pool padding.
fn dummy(id: &str, kind: CardKind) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.to_owned(),
        kind,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: agricola_re_ai::cards::PostPlayDestination::PlayedArea,
    }
}

/// The band-C pool padded to a dealable two-seat set (7 minors + 7
/// occupations per seat), mirroring the band_c.rs production fixture.
fn c018_set() -> CardSet {
    let mut definitions: Vec<CardDefinition> = verified_band_c_cards()
        .into_iter()
        // C142 てき屋's MinimumPlayers(3) prerequisite has no active effect at
        // two players, so its definition cannot be projected into a 2p set
        // (same convention as the band_c.rs production fixture). C144 蓋屋根の改変業者
        // (main's 3+ player occupation) is filtered the same way.
        .filter(|c| c.id != "C142" && c.id != "C144")
        .collect();
    definitions.push(dummy("M9X0", CardKind::MinorImprovement));
    definitions.push(dummy("M9X1", CardKind::MinorImprovement));
    for i in 0..10 {
        definitions.push(dummy(&format!("O9X{i}"), CardKind::Occupation));
    }
    CardSet { definitions }
}

fn c018_hands() -> Vec<Vec<String>> {
    let mut seat0_minors = vec![
        "C018".to_string(),
        "C004".to_string(),
        "C005".to_string(),
        "C006".to_string(),
        "C007".to_string(),
        "C017".to_string(),
        "C068".to_string(),
    ];
    let mut seat1_minors = vec![
        "C055".to_string(),
        "C059".to_string(),
        "C063".to_string(),
        "C076".to_string(),
        "C083".to_string(),
        "M9X0".to_string(),
        "M9X1".to_string(),
    ];
    let mut seat0_occs = vec![
        "C106".to_string(),
        "C111".to_string(),
        "C116".to_string(),
        "C147".to_string(),
        "O9X0".to_string(),
        "O9X1".to_string(),
        "O9X2".to_string(),
    ];
    let mut seat1_occs: Vec<String> = (3..10).map(|i| format!("O9X{i}")).collect();
    seat0_minors.append(&mut seat0_occs);
    seat1_minors.append(&mut seat1_occs);
    vec![seat0_minors, seat1_minors]
}

fn field(crop: Option<Crop>, remaining: u8) -> Tile {
    Tile::Field { crop, remaining }
}

fn cultivated_player() -> Player {
    // Rooms stay at cells 0 and 5 (Player::new); cells 1-4 are free farmyard.
    let mut p = Player::new(0, 0);
    p.played_cards.push("C018".into());
    p.farm[1].tile = field(Some(Crop::Grain), 2);
    p.farm[2].tile = field(Some(Crop::Vegetable), 1);
    p.farm[3].tile = field(Some(Crop::Grain), 1);
    p
}

#[test]
fn c018_normal_discards_the_whole_stack_and_plows_one_field() {
    let mut p = cultivated_player();
    let (discarded, plowed) = apply_field_clear_and_plow(&mut p, 1, 4, 3, 1).unwrap();
    assert_eq!(
        discarded, 2,
        "grain_removed: the whole stack leaves the farm"
    );
    assert_eq!(plowed, 1, "fields_plowed: one space becomes a field");
    assert_eq!(
        p.farm[1].tile,
        field(None, 0),
        "the cleared field stays plowed"
    );
    assert_eq!(p.farm[4].tile, field(None, 0), "the empty space is plowed");
    assert_eq!(p.fields(), 4);
    assert_eq!(p.supply.grain, 0, "discards never enter the supply");
    // Field stones are an independent counter and survive the discard.
    let mut stoned = cultivated_player();
    stoned.farm[1].field_stones = 1;
    apply_field_clear_and_plow(&mut stoned, 1, 4, 3, 1).unwrap();
    assert_eq!(stoned.farm[1].field_stones, 1);
}

#[test]
fn c018_boundary_two_cultivated_fields_effect_not_allowed() {
    let mut p = Player::new(0, 0);
    p.played_cards.push("C018".into());
    p.farm[1].tile = field(Some(Crop::Grain), 2);
    p.farm[2].tile = field(Some(Crop::Vegetable), 1);
    let result = apply_field_clear_and_plow(&mut p, 1, 3, 3, 1);
    assert!(
        result.is_err(),
        "effect_allowed = false below three cultivated fields"
    );
    assert_eq!(p.farm[1].tile, field(Some(Crop::Grain), 2));
    assert_eq!(p.farm[2].tile, field(Some(Crop::Vegetable), 1));
    assert_eq!(p.farm[3].tile, Tile::Empty, "no plow happened");
}

#[test]
fn c018_play_costs_two_wood_and_stays_in_the_played_area() {
    let mut game = Game::with_cards_and_hands(
        Config {
            seed: 7, // round 1 reveals the Major Improvement space
            ..Config::default()
        },
        c018_set(),
        c018_hands(),
    )
    .unwrap();
    game.public.players[0].supply.wood = 2;
    let action = Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "C018".into(),
        },
    };
    game.validate_action(&action).unwrap();
    game.apply(action).unwrap();
    let owner = &game.public.players[0];
    assert_eq!(owner.supply.wood, 0, "C018 costs exactly 2 wood");
    assert!(
        owner.played_cards.iter().any(|c| c == "C018"),
        "the card stays in front of the owner (played area)"
    );
    // Without the wood the play fails closed.
    let mut broke = Game::with_cards_and_hands(
        Config {
            seed: 7,
            ..Config::default()
        },
        c018_set(),
        c018_hands(),
    )
    .unwrap();
    broke.public.players[0].supply.wood = 1;
    let denied = Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "C018".into(),
        },
    };
    assert!(broke.apply(denied).is_err(), "2 wood are required");
}

#[test]
fn c018_timing_pending_never_fires_automatically() {
    let mut game = Game::with_cards_and_hands(
        Config {
            seed: 7,
            ..Config::default()
        },
        c018_set(),
        c018_hands(),
    )
    .unwrap();
    game.public.players[0].supply.wood = 2;
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "C018".into(),
        },
    })
    .unwrap();
    // Three cultivated fields with standing stacks, then one ordinary worker
    // placement: the "any time" effect must not fire in between.
    {
        let p = &mut game.public.players[0];
        p.farm[1].tile = field(Some(Crop::Grain), 2);
        p.farm[2].tile = field(Some(Crop::Vegetable), 1);
        p.farm[3].tile = field(Some(Crop::Grain), 1);
    }
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    let owner = &game.public.players[0];
    assert_eq!(
        owner.farm[1].tile,
        field(Some(Crop::Grain), 2),
        "automatic_effect_execution_allowed = false: the stack stands"
    );
    assert_eq!(
        owner.farm[4].tile,
        Tile::Empty,
        "no field was plowed behind the player's back"
    );
    assert!(
        game.pending.is_none(),
        "the dormant effect never raises a decision"
    );
    // The explicit route remains the only execution channel (for the future
    // free-action API, which must define the hand boundary first).
    let (discarded, plowed) =
        apply_field_clear_and_plow(&mut game.public.players[0], 1, 4, 3, 1).unwrap();
    assert_eq!((discarded, plowed), (2, 1));
}

#[test]
fn c018_definition_is_the_dormant_anytime_effect() {
    let set = c018_set();
    let card = set.definition("C018").unwrap();
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(agricola_re_ai::model::Good::Wood, 2)]);
    assert_eq!(card.points, 0);
    assert_eq!(
        card.effects,
        vec![CardEffect::FieldClearAndPlow {
            requires_cultivated_fields: 3,
            fields_to_clear: 1,
            plow_amount: 1,
        }]
    );
    // Fail-closed: the anytime trigger stays unresolved in the spec until the
    // free-action API is specified (C018-timing-pending).
    let spec = std::fs::read_to_string("data/bga-card-specs/C018.json")
        .expect("the C018 spec JSON must stay in the repository");
    assert!(
        spec.contains("\"status\": \"needs_resolution\""),
        "review.status must stay needs_resolution while the anytime trigger is unresolved"
    );
    assert!(
        spec.contains("\"implementation_status\": \"implemented\""),
        "the effect itself is implemented through the explicit handler route"
    );
}
