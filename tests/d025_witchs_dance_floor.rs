//! Boundary tests for D025 魔女の踊り場 (Witch's Dance Floor) — CardKind::MultiType.
//!
//! D025 (Dulcinaria deck) is the 3-role card: a sowable card-field, an
//! occupation, and a no-effect Fireplace major improvement, playable ONLY via
//! the minor-improvement action (spec case `D025-multi-role`). Per the Lookout
//! dev errata (BGG #2592254) it grants no Fireplace conversion/baking, and the
//! printed text (PlayAgricola card DB / Compendium v4.1) has NO on-play plow —
//! so the definition carries no effects. Per BGG #2555413 it counts as at most
//! one of its roles per single condition check; the per-check role choice is
//! not implemented yet, so role counting stays fail-closed (the occupation-side
//! boundary lives in `band_d_tests::d025_multi_type_counts_no_role_until_role_choice_exists`).
//!
//! Until the multi-role foundation lands, the card is catalogued but not dealt
//! (`registry.rs::has_unwired_gameplay_effect`), so the play tests teleport it
//! into a hand the same way tests/a108_mushroom_collector.rs teleports A108.
//!
//! The field role IS live (Issue #3327): playing the card registers one
//! standard virtual card field from `card_zones::play_from_hand_in_round`
//! (via the shared `multi_role_card_ops` helper), so the printed
//! 「このカードは種をまける畑であり」 holds from the moment of play. The
//! occupation and Fireplace roles stay counting-only/fail-closed (BGG
//! #2555413) and grant no conversion (errata BGG #2592254).

use agricola_re_ai::card_field::CardFieldCrop;
use agricola_re_ai::card_field::CardFieldSpec;
use agricola_re_ai::card_field::SowHarvestLike;
use agricola_re_ai::card_field::register_card_field;
use agricola_re_ai::cards::{
    card_set_for_game, improvement_count_in_front, verified_band_d_cards, CardKind, CardSet,
};
use agricola_re_ai::engine::{card_field_sow_cell, Action, Detail, Plant};
use agricola_re_ai::model::{Config, Crop, Game, Player, RoundCard, Space};

fn config(players: usize, seed: u64) -> Config {
    Config {
        seed,
        additional_action_space_enabled: false,
        players,
    }
}

/// The standard 2-player card set extended with D025 (pool-excluded by design,
/// so `card_set_for_game` alone never carries it).
fn set_with_d025() -> CardSet {
    let mut set = card_set_for_game(2, true);
    set.definitions.extend(
        verified_band_d_cards()
            .into_iter()
            .filter(|c| c.id == "D025"),
    );
    set
}

/// A 2-player card game whose active player holds D025. `CardState::deal`
/// splits only the two printed kinds, so a MultiType card starts in no zone
/// and teleporting it into the active hand keeps the one-zone partition.
fn game_with_d025_in_hand() -> Game {
    let mut game = Game::with_cards(config(2, 0xD025), set_with_d025())
        .expect("card-enabled game with the D025 definition");
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "D025");
    }
    game.cards.undealt.retain(|id| id != "D025");
    let seat = game.public.active_player;
    game.cards.hands[seat].push("D025".to_string());
    game
}

/// The band registers D025 as the MultiType card with the printed cost/points
/// and no effects (errata: no Fireplace conversion; printed text: no plow).
#[test]
fn d025_is_a_costless_zero_point_effectless_multi_type_card() {
    let set = CardSet {
        definitions: verified_band_d_cards(),
    };
    let d025 = set
        .definition("D025")
        .expect("D025 must be registered in band D");
    assert_eq!(d025.kind, CardKind::MultiType);
    assert!(d025.cost.is_empty(), "D025 has no printed cost");
    assert_eq!(d025.points, 0, "D025 prints 0 VP");
    assert!(
        d025.effects.is_empty(),
        "no printed on-play plow: BGG #2592254 denies the Fireplace conversion and the printed text has no plow"
    );
}

/// Spec case `D025-multi-role`: playable via the minor-improvement action and
/// it stays in the play area afterwards.
#[test]
fn d025_is_playable_via_the_minor_improvement_action() {
    let mut game = game_with_d025_in_hand();
    let seat = game.public.active_player;
    game.apply_with_decisions(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "D025".to_string(),
        },
    })
    .expect("D025 must be playable via the minor-improvement action");
    assert!(
        game.public.players[seat]
            .played_cards
            .iter()
            .any(|id| id == "D025"),
        "played D025 stays in the play area (post_play: played_area)"
    );
    assert!(
        !game.cards.hands[seat].iter().any(|id| id == "D025"),
        "the played card leaves the hand"
    );
}

/// Play D025 through its only legal channel (「小さい進歩」アクション) and
/// return the seat whose hand carried it.
fn play_d025_via_minor_improvement(game: &mut Game) -> usize {
    let seat = game.public.active_player;
    game.apply_with_decisions(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "D025".to_string(),
        },
    })
    .expect("D025 must be playable via the minor-improvement action");
    seat
}

/// Issue #3327 — ledger `card_text` 「このカードは種をまける畑であり」:
/// the play itself installs exactly one standard virtual card field. It is the
/// printed card (never a farmyard tile), it carries one empty sowable slot for
/// grain or vegetables, and it counts as one field. Spec `post_play.notes`
/// (`data/bga-card-specs/D025.json`) and BGG #2555413: the field role is the
/// only role this check consumes — the occupation / Fireplace sides stay
/// fail-closed (see the counting tests here and in `band_d_tests`).
#[test]
fn d025_play_registers_one_standard_sowable_card_field() {
    let mut game = game_with_d025_in_hand();
    let farm_fields_before = game.public.players[game.public.active_player].farm_fields();
    let seat = play_d025_via_minor_improvement(&mut game);

    let owner = &game.public.players[seat];
    assert_eq!(owner.card_fields.len(), 1, "the play registers one card field");
    let field = &owner.card_fields[0];
    assert_eq!(field.spec.card_id, "D025");
    assert_eq!(field.spec.counts_as_fields, 1);
    assert_eq!(field.spec.plants_as_fields, 1);
    assert_eq!(
        field.spec.allowed_crops,
        vec![CardFieldCrop::Grain, CardFieldCrop::Vegetable],
        "a sowable field takes grain and vegetables like a normal field"
    );
    assert_eq!(field.spec.sow_harvest_like, SowHarvestLike::StandardCrop);
    assert!(!field.spec.is_farmyard_tile, "the card is not a farmyard tile");
    assert_eq!(field.slots, vec![None], "one empty sowable slot");
    assert_eq!(
        owner.farm_fields(),
        farm_fields_before,
        "the card field occupies no farmyard cell at all"
    );
    assert_eq!(
        owner.fields(),
        farm_fields_before + 1,
        "the field role counts as one field for field-count checks"
    );

    // One copy per deck: a second registration fails closed.
    let duplicate = register_card_field(
        &mut game.public.players[seat],
        CardFieldSpec::standard("D025"),
    );
    assert!(duplicate.is_err(), "a duplicate D025 card field fails closed");
}

/// Issue #3327 — representative scenario for the field role: once played, the
/// ordinary 「種をまく」 space sows grain onto the card field (1 seed paid from
/// the supply, the standard 3 placed) exactly like a farmyard field. Without
/// the on-play registration this Sow is illegal, so the test pins the wiring
/// in `card_zones::play_from_hand_in_round`.
#[test]
fn d025_card_field_sows_grain_through_the_grain_utilization_space() {
    let mut game = game_with_d025_in_hand();
    let seat = play_d025_via_minor_improvement(&mut game);

    game.public.players[seat].supply.grain = 1;
    if !game.public.revealed.contains(&RoundCard::GrainUtilization) {
        game.public.revealed.push(RoundCard::GrainUtilization);
    }
    game.public.used.remove(&Space::GrainUtilization);
    game.public.active_player = seat;
    game.public.workers_placed[seat] = 0;

    game.apply_with_decisions(Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![Plant {
                cell: card_field_sow_cell(0, 0),
                crop: Crop::Grain,
                extra: false,
            }],
            bake: 0,
        },
    })
    .expect("the registered D025 card field must be a legal sow target");

    let owner = &game.public.players[seat];
    assert_eq!(owner.supply.grain, 0, "the sow pays one seed");
    let field = &owner.card_fields[0];
    let planted = field.slots[0].as_ref().expect("grain on the card field");
    assert_eq!(planted.crop, CardFieldCrop::Grain);
    assert_eq!(
        planted.remaining, 3,
        "standard grain stack: 3 placed (1 seed + 2 from the general supply)"
    );
}

/// Spec case `D025-multi-role`: the occupation action must reject D025
/// (「小さい進歩」アクションでのみプレイ可能; docs/rule-decisions.md 2026-12-14
/// Lane-C Batch C0).
#[test]
fn d025_is_not_playable_via_the_occupation_action() {
    let mut game = game_with_d025_in_hand();
    let seat = game.public.active_player;
    let result = game.apply_with_decisions(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D025".to_string(),
        },
    });
    assert!(
        result.is_err(),
        "D025 must not be playable via the occupation action"
    );
    assert!(
        !game.public.players[seat]
            .played_cards
            .iter()
            .any(|id| id == "D025"),
        "the rejected play must not move D025 into the play area"
    );
    assert!(
        game.cards.hands[seat].iter().any(|id| id == "D025"),
        "the rejected play must keep D025 in the hand"
    );
}

/// BGG #2555413: at most ONE role per single condition check; the per-check
/// role choice is unimplemented, so the improvement side counts D025 as no
/// improvement (fail-closed; see band_d_tests for the occupation side).
#[test]
fn multi_type_stays_fail_closed_in_improvement_counting() {
    let set = CardSet {
        definitions: verified_band_d_cards(),
    };
    let mut player = Player::new(0, 0);
    player.played_cards.push("D025".to_string());
    assert_eq!(
        improvement_count_in_front(&set, &player),
        0,
        "the improvement (fireplace) side of D025 must not be counted yet"
    );
}

/// Same policy as `d127_is_catalogued_but_not_dealt...` (tests/
/// unified_deal_pool.rs): D025 keeps its registry entry but the multi-role
/// foundation is not live, so no deal pool may hand it out yet.
#[test]
fn d025_is_catalogued_but_not_dealt_until_the_multi_role_foundation_is_live() {
    let registry =
        agricola_re_ai::registry::build_default_registry().expect("default registry builds");
    let card = registry
        .get_by_external("D025")
        .expect("keep the upstream D025 definition");
    assert_eq!(card.kind, CardKind::MultiType);
    for players in 2..=4 {
        assert!(
            card_set_for_game(players, true)
                .definition("D025")
                .is_none(),
            "do not deal D025 at {players}p until the multi-role foundation is live"
        );
    }
}
