//! D142 Potato Planter: normal play route (Game::apply) end-of-work gain.
#[path = "card_scenarios/harness.rs"]
mod harness;

use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Good, Space};
use harness::Scenario;

fn harmless(s: &Scenario) -> Space {
    // Pick any currently legal space other than Clay Pit / Reed Bank that
    // applies cleanly with Detail::None and does not pause the game
    // (trial on a clone, so a detail-requiring candidate is skipped).
    for space in s.game.legal_spaces() {
        if matches!(space, Space::ClayPit | Space::ReedBank) {
            continue;
        }
        let mut trial = s.game.clone();
        if trial
            .apply(Action {
                space,
                detail: Detail::None,
            })
            .is_ok()
            && trial.pending.is_none()
        {
            return space;
        }
    }
    panic!("a harmless legal space must exist");
}

/// Runs one 3-player round 1 (6 worker placements, owner is player 0):
/// owner's two actions and player 1's first action are the given spaces
/// (None = harmless filler avoiding Clay Pit / Reed Bank).
fn run(owner_first: Option<Space>, owner_second: Option<Space>, p1_first: Option<Space>) -> u32 {
    let mut s = Scenario::new(3);
    s.set_round(1)
        .place_played_card(0, "D142")
        .set_good(0, Good::Vegetable, 0);
    let filler = |s: &Scenario| harmless(s);
    // Turn order: p0, p1, p2, p0, p1, p2.
    s.must_apply(owner_first.unwrap_or_else(|| filler(&s)), Detail::None);
    s.must_apply(p1_first.unwrap_or_else(|| filler(&s)), Detail::None);
    s.must_apply(filler(&s), Detail::None);
    assert_eq!(s.game.public.active_player, 0);
    s.must_apply(owner_second.unwrap_or_else(|| filler(&s)), Detail::None);
    s.must_apply(filler(&s), Detail::None);
    s.must_apply(filler(&s), Detail::None);
    assert_eq!(s.game.public.round, 2, "round 1 must have completed");
    s.player(0).supply.vegetable
}

#[test]
fn d142_clay_pit_occupied_reed_free_gains_one_vegetable() {
    assert_eq!(run(Some(Space::ClayPit), None, None), 1);
}

#[test]
fn d142_reed_bank_occupied_clay_free_gains_one_vegetable() {
    assert_eq!(run(Some(Space::ReedBank), None, None), 1);
}

#[test]
fn d142_no_gain_when_other_player_occupies_the_other_space() {
    assert_eq!(run(Some(Space::ClayPit), None, Some(Space::ReedBank)), 0);
    assert_eq!(run(Some(Space::ReedBank), None, Some(Space::ClayPit)), 0);
}

#[test]
fn d142_no_gain_when_owner_occupies_both_spaces() {
    assert_eq!(run(Some(Space::ClayPit), Some(Space::ReedBank), None), 0);
}

#[test]
fn d142_no_gain_when_neither_space_is_occupied_by_owner() {
    assert_eq!(run(None, None, None), 0);
    assert_eq!(run(None, None, Some(Space::ReedBank)), 0);
}