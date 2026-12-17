//! D020 折り返し鋤 (Turnwrest Plow) scenario tests.
//!
//! Rebuilt from PR #941 ("test(card-scenarios): 実装済みカード10枚のRustシナリオ
//! テストを追加"). On current main the other nine cards of that PR already have
//! integrated scenario tests (A008/A012/A038/A078/A125 in `band_a.rs`,
//! B013/B061 in `band_b.rs`, C076 in `band_c.rs`, E051 in
//! `tests/e051_whale_oil.rs`), so only the still-uncovered D020 scenarios are
//! carried here.
//!
//! Expectations are pinned to the compiled definition in
//! `src/cards/counter_cards.rs`: cost wood 2 + stone 1 (a recorded
//! `cost-differs-from-spec` finding in `tests/test_card_impl_diff.py`; the spec
//! JSON lists wood 3) and `OnPlayPlaceFieldTilesOnCard { amount: 2 }`, which the
//! engine stores as the card's `Good::Food` counter in
//! `public.card_accumulations`. The printed 2-occupation prerequisite is not
//! encoded in the runtime definition, so the prerequisite boundary case stays
//! with the spec-level test `data/bga-card-tests/D020.json`
//! ("D020-not-triggered") instead of asserting engine behavior that does not
//! exist. Card implementation (`src/`) and data (`data/`) are not changed.

use super::harness::Scenario;
use agricola_re_ai::engine::Detail;
use agricola_re_ai::model::{Good, Space};

/// D020-normal: playing the card pays its engine cost (2 wood + 1 stone) and
/// puts 2 field tiles on the card instead of on the farm.
#[test]
fn d020_play_places_two_field_tiles_on_the_card() {
    let mut s = Scenario::new(2);
    s.add_played_occupations(0, 2, &["D020"]);
    s.give_hand_card(0, "D020");
    s.set_good(0, Good::Wood, 2);
    s.set_good(0, Good::Stone, 1);

    s.play_minor("D020").expect("D020 must be playable");

    assert_eq!(s.good(0, Good::Wood), 0, "the 2 wood cost is paid");
    assert_eq!(s.good(0, Good::Stone), 0, "the 1 stone cost is paid");
    // Field tiles parked on the card are kept in the card-accumulation ledger
    // under the card id (the Food counter carries the tile count).
    let tiles_on_card = s
        .game
        .public
        .card_accumulations
        .get(&0)
        .and_then(|by_card| by_card.get("D020"))
        .and_then(|by_good| by_good.get(&Good::Food))
        .copied();
    assert_eq!(
        tiles_on_card,
        Some(2),
        "two field tiles are stored on the card"
    );
    assert_eq!(s.player(0).fields(), 0, "no field reaches the farm yet");
}

/// D020-boundary: without the card, using Farmland plows exactly one field, so
/// the up-to-2 additional plows have to come from the card.
#[test]
fn d020_without_the_card_farmland_plows_one_field() {
    let mut s = Scenario::new(2);
    let before = s.player(0).fields();

    s.must_apply(Space::Farmland, Detail::Plow { cell: 1 });

    assert_eq!(s.player(0).fields(), before + 1);
}
