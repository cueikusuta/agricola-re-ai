//! Boundary tests for D025 魔女の踊り場 (Witch's Dance Floor) — CardKind::MultiType.
//!
//! D025 is simultaneously a field, an occupation and a furnace (big improvement)
//! with no ongoing effect. It is played via the small-improvement action and, on
//! play, plows 1 field (オンプレイ畑生成). MultiType must count toward its
//! multiple roles without changing any single-kind card's role judgment.

use agricola_re_ai::cards::{
    verified_band_d_cards, CardKind, CardSet, improvement_count_in_front, occupation_count,
};
use agricola_re_ai::engine::auto_plow_fields;
use agricola_re_ai::model::Player;

fn band_d_set() -> CardSet {
    CardSet {
        definitions: verified_band_d_cards(),
    }
}

#[test]
fn d025_is_multi_type() {
    let set = band_d_set();
    let d025 = set
        .definition("D025")
        .expect("D025 must be registered in band D");
    assert_eq!(d025.kind, CardKind::MultiType);
}

#[test]
fn multi_type_counts_as_occupation() {
    let set = band_d_set();
    let mut player = Player::new(0, 0);
    player.played_cards.push("D025".to_string());
    // D025 (MultiType) is also an occupation.
    assert_eq!(occupation_count(&set, &player), 1);
}

#[test]
fn multi_type_counts_as_improvement() {
    let set = band_d_set();
    let mut player = Player::new(0, 0);
    player.played_cards.push("D025".to_string());
    // D025 (MultiType) is also a furnace / big improvement.
    assert_eq!(improvement_count_in_front(&set, &player), 1);
}

#[test]
fn on_play_plows_one_field() {
    let mut player = Player::new(0, 0);
    assert_eq!(player.fields(), 0);
    auto_plow_fields(&mut player, 1, false, false).expect("plowing 1 field must succeed");
    assert_eq!(player.fields(), 1);
}
