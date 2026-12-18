//! D020 折り返し鋤 (Turnwrest Plow) scenario tests.
//!
//! Rebuilt from PR #941 ("test(card-scenarios): 実装済みカード10枚のRustシナリオ
//! テストを追加"). On current main the other nine cards of that PR already have
//! integrated scenario tests (A008/A012/A038/A078/A125 in `band_a.rs`,
//! B013/B061 in `band_b.rs`, C076 in `band_c.rs`, E051 in
//! `tests/e051_whale_oil.rs`), so only the still-uncovered D020 scenarios are
//! carried here.
//!
//! The scenarios pin the compiled definition in `src/cards/counter_cards.rs`
//! (`verified_band_d_counter_cards`). Two printed rules are NOT encoded by
//! that definition; the gaps are recorded in the tracking files instead of
//! being re-decided (or blessed) here:
//!
//! - Cost: the compiled definition charges wood 2 + stone 1, while the
//!   printed card, BGA and `data/bga-card-specs/D020.json` list wood 3. That
//!   difference is the recorded `cost-differs-from-spec` hard finding
//!   (`docs/card-implementation-diff.json`, pinned in
//!   `tests/test_card_impl_diff.py`). The normal-play scenario supplies the
//!   printed cost on top of the compiled one and pins the compiled deduction,
//!   so a future cost correction fails this test loudly instead of silently.
//! - Prerequisite: the printed card requires 2 occupations, but the compiled
//!   definition carries no `CardEffect::Prerequisite` (the implementation diff
//!   lists `requirements: []`). The rejection case stays with the spec-level
//!   contract `data/bga-card-tests/D020.json` ("D020-not-triggered"); the
//!   dedicated test below pins the current ungated play so the gap stays
//!   executable in Rust until the prerequisite is encoded in the definition.
//!
//! The main persistent effect — field tiles parked on the card, consumed for
//! additional plowing when the owner uses Farmland or Cultivation — is driven
//! through the real engine placement path. On this build
//! `AfterWorkerPlowExtraFromCard` resolves as stock consumption
//! (`min(tiles_on_card, max)` per use); the interactive extra-field decision
//! is tracked as unresolved in `data/bga-card-tests/D020.json`. The compiled
//! definition repeats the same effect for Cultivation, so the Farmland
//! scenario pins the shared handler. Card implementation (`src/`) and data
//! (`data/`) are not changed by this file.

use super::harness::Scenario;
use agricola_re_ai::engine::Detail;
use agricola_re_ai::model::{Good, Space};

/// Field tiles currently parked on `player`'s D020. `OnPlayPlaceFieldTilesOnCard`
/// keeps them in the card-accumulation ledger as the card's `Good::Food`
/// counter; the `Player::card_fields` mechanism (counted by
/// `Player::fields()`) is a separate feature this build does not feed for
/// D020.
fn tiles_on_card(s: &Scenario, player: usize) -> Option<u32> {
    s.game
        .public
        .card_accumulations
        .get(&player)
        .and_then(|by_card| by_card.get("D020"))
        .and_then(|by_good| by_good.get(&Good::Food))
        .copied()
}

/// D020-normal: playing the card stores 2 field tiles on it. The supply holds
/// the printed cost (wood 3) on top of the compiled inputs; the engine
/// deducts its compiled cost (wood 2 + stone 1) — the recorded
/// `cost-differs-from-spec` divergence, not a spec claim.
#[test]
fn d020_play_stores_two_field_tiles_on_the_card_and_pays_the_compiled_cost() {
    let mut s = Scenario::new(2);
    // 2 played occupations keep the play spec-legal (printed prerequisite).
    s.add_played_occupations(0, 2, &["D020"]);
    s.give_hand_card(0, "D020");
    s.set_good(0, Good::Wood, 3);
    s.set_good(0, Good::Stone, 1);

    s.play_minor("D020").expect("D020 must be playable");

    assert_eq!(
        s.good(0, Good::Wood),
        1,
        "the compiled cost deducts 2 of the 3 wood (printed cost is wood 3; \
         divergence recorded as cost-differs-from-spec)"
    );
    assert_eq!(
        s.good(0, Good::Stone),
        0,
        "the compiled cost deducts the stone"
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

/// D020 main effect: after the card is played, the owner's Farmland use
/// consumes the parked field tiles (up to `max` = 2 per use). This build
/// plows only the base Farmland field; the interactive extra-field decision
/// is tracked as unresolved (see the module docs).
#[test]
fn d020_owner_farmland_use_consumes_the_parked_field_tiles() {
    let mut s = Scenario::new(2);
    s.add_played_occupations(0, 2, &["D020"]);
    s.give_hand_card(0, "D020");
    s.set_good(0, Good::Wood, 3);
    s.set_good(0, Good::Stone, 1);
    s.play_minor("D020").expect("D020 must be playable");
    assert_eq!(tiles_on_card(&s, 0), Some(2));

    // P1 passes through Day Laborer, then the owner plows on Farmland.
    s.must_apply(Space::DayLaborer, Detail::None);
    s.must_apply(Space::Farmland, Detail::Plow { cell: 1 });

    assert_eq!(
        tiles_on_card(&s, 0),
        None,
        "the Farmland use consumes min(2 tiles, max 2) from the card; \
         the ledger drops a zeroed counter entry entirely \
         (`set_card_counter` removes zero entries), so the lookup is None, \
         not Some(0)"
    );
    assert_eq!(
        s.player(0).fields(),
        1,
        "this build plows only the base Farmland field; the extra-field \
         decision is not part of this engine build"
    );
}

/// D020 boundaries: the tile stock is only consumed when the OWNER uses a
/// plow space. Another player's Farmland use leaves the owner's tiles alone,
/// and the owner's own non-plow placement leaves them alone, too.
#[test]
fn d020_tiles_stay_when_the_space_or_the_owner_does_not_match() {
    let mut s = Scenario::new(2);
    s.add_played_occupations(0, 2, &["D020"]);
    s.give_hand_card(0, "D020");
    s.set_good(0, Good::Wood, 3);
    s.set_good(0, Good::Stone, 1);
    s.play_minor("D020").expect("D020 must be playable");

    // The opponent's Farmland use must not touch the owner's stock.
    s.must_apply(Space::Farmland, Detail::Plow { cell: 1 });
    assert_eq!(
        tiles_on_card(&s, 0),
        Some(2),
        "P1's Farmland use is not D020's trigger"
    );
    assert_eq!(s.player(1).fields(), 1, "P1 plows their own base field");
    assert_eq!(s.player(0).fields(), 0, "the owner gains no field");

    // The owner's own non-plow placement does not consume either.
    s.must_apply(Space::Fishing, Detail::None);
    assert_eq!(
        tiles_on_card(&s, 0),
        Some(2),
        "only Farmland/Cultivation uses consume the parked tiles"
    );
}

/// D020 prerequisite gap: the printed card requires 2 occupations, but the
/// compiled definition has no `CardEffect::Prerequisite`, so this build plays
/// it with a single occupation. The intended rejection stays in
/// `data/bga-card-tests/D020.json` ("D020-not-triggered"); this test pins the
/// current ungated behavior so the gap stays executable until the
/// prerequisite is encoded in the card definition (a `src/` change outside
/// this test-only PR).
#[test]
fn d020_this_build_does_not_gate_play_on_the_two_occupation_prerequisite() {
    let mut s = Scenario::new(2);
    s.add_played_occupations(0, 1, &["D020"]);
    s.give_hand_card(0, "D020");
    s.set_good(0, Good::Wood, 2);
    s.set_good(0, Good::Stone, 1);

    s.play_minor("D020")
        .expect("this build does not encode the printed 2-occupation prerequisite");

    assert_eq!(
        tiles_on_card(&s, 0),
        Some(2),
        "the ungated play still stores the two field tiles"
    );
}
