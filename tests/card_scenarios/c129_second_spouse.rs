//! C129 二人目の配偶者 (Second Spouse) scenario tests.
//!
//! Spec: data/bga-card-specs/C129.json (bga_checked; passive-only).
//! Contract: data/bga-card-tests/C129.json (C129-normal / C129-urgent-child-wish
//! / C129-round-11 / C129-round-12 / C129-round-13 / C129-round-14 /
//! C129-unoccupied / C129-own-occupant / C129-other-second-person /
//! C129-card-not-played / C129-two-player / C129-other-wish-space /
//! C129-with-a026).
//!
//! C129 is an occupation (cost 0, 0 points, 3+ players) whose ongoing passive
//! lets the owner use Urgent Wish for Children (`FamilyGrowthNoRoom`, rounds
//! 12-13) even when it is occupied by exactly one other player's FIRST person
//! placed that round, provided the owner has no person there and no 2nd/3rd+
//! person occupies it.
//!
//! Coverage (via the public `Game::legal_spaces`, which consults the same
//! `passive_shared_space_allowed` C129 gate as the worker-apply path):
//! - round 12 / 13: Urgent Wish for Children is legal for the C129 owner when
//!   occupied by exactly one other player's first person of the round and the
//!   owner has no person there
//! - round 11 / 14: outside rounds 12-13 → not legal
//! - unoccupied: usable by the base rule → legal (C129 does not break it)
//! - own occupant: re-entry by the owner is not a C129 share → not legal
//! - other player's 2nd/3rd person: not the first person → not legal
//! - C129 not played: an occupied Urgent Wish is not shareable → not legal
//! - FamilyGrowthWithRoom (Basic Wish): C129 covers only Urgent Wish → not legal
//! - C129 + A026: the two sharing rules are independent; C129 still permits
//!   Urgent Wish sharing
//! - 2-player: C129 is ineligible (MinimumPlayers(3)) → not in the card pool

use super::harness::Scenario;
use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::engine::Detail;
use agricola_re_ai::model::{RoundCard, Space};

/// Space under test: Urgent Wish for Children.
const URGENT_WISH: Space = Space::FamilyGrowthNoRoom;
/// Basic Wish for Children (covered by A026, not C129).
const BASIC_WISH: Space = Space::FamilyGrowthWithRoom;

/// Common scaffolding for the C129-owner tests: 3 players, `round`, P0 is the
/// active C129 owner with two family members and enough rooms to grow, and C129
/// in P0's played area.
fn c129_owner_setup(s: &mut Scenario, round: u8) {
    s.set_round(round)
        .set_family(0, 2)
        .set_rooms(0, 3)
        .place_played_card(0, "C129");
    s.game.public.active_player = 0;
}

/// Occupy `space` in a hand-built fixture.
fn commit_occupant(s: &mut Scenario, space: Space, player: usize) {
    s.game.public.used.insert(space);
    s.game.public.space_occupant_owner.insert(space, player);
    *s.game.public.space_occupants.entry(space).or_insert(0) += 1;
    if space == URGENT_WISH && s.game.public.workers_placed[player] == 0 {
        s.game.public.c129_urgent_wish_first_worker = Some(player);
    }
    s.game.public.workers_placed[player] += 1;
}

fn occupy_urgent_by_p1_first(s: &mut Scenario) {
    commit_occupant(s, URGENT_WISH, 1);
}

fn occupy_basic_by_p1_first(s: &mut Scenario) {
    commit_occupant(s, BASIC_WISH, 1);
}

fn urgent_is_legal(s: &Scenario) -> bool {
    s.game.legal_spaces().contains(&URGENT_WISH)
}

/// Round 12: the C129 owner may share Urgent Wish for Children occupied by
/// another player's first person placed that round.
#[test]
fn c129_round_12_other_first_person_allowed() {
    let mut s = Scenario::new(3);
    c129_owner_setup(&mut s, 12);
    s.reveal_round_card(RoundCard::FamilyGrowthNoRoom);
    s.game.public.active_player = 1;
    s.must_apply(URGENT_WISH, Detail::None);
    s.game.public.active_player = 1;
    s.must_apply(Space::Forest, Detail::None);
    assert_eq!(s.game.public.workers_placed[1], 2);
    s.game.public.active_player = 0;
    assert!(
        urgent_is_legal(&s),
        "a later placement elsewhere does not change who first occupied Urgent Wish"
    );
    let family_before = s.player(0).family;
    s.must_apply(URGENT_WISH, Detail::None);
    assert_eq!(s.player(0).family, family_before + 1);
    assert_eq!(s.game.public.space_occupants.get(&URGENT_WISH), Some(&2));
}

/// Round 13: inside rounds 12-13, so C129 permits sharing.
#[test]
fn c129_round_13_allowed() {
    let mut s = Scenario::new(3);
    c129_owner_setup(&mut s, 13);
    occupy_urgent_by_p1_first(&mut s);
    assert!(
        urgent_is_legal(&s),
        "round 13: C129 owner may share Urgent Wish for Children"
    );
}

/// Round 11 is outside rounds 12-13, so C129 does not permit sharing.
#[test]
fn c129_round_11_not_allowed() {
    let mut s = Scenario::new(3);
    c129_owner_setup(&mut s, 11);
    occupy_urgent_by_p1_first(&mut s);
    assert!(!urgent_is_legal(&s), "round 11 is outside rounds 12-13");
}

/// Round 14 is outside rounds 12-13, so C129 does not permit sharing.
#[test]
fn c129_round_14_not_allowed() {
    let mut s = Scenario::new(3);
    c129_owner_setup(&mut s, 14);
    occupy_urgent_by_p1_first(&mut s);
    assert!(!urgent_is_legal(&s), "round 14 is outside rounds 12-13");
}

/// An unoccupied Urgent Wish for Children space is usable by the base rule;
/// C129 does not break normal use.
#[test]
fn c129_unoccupied_allowed() {
    let mut s = Scenario::new(3);
    c129_owner_setup(&mut s, 12);
    s.reveal_round_card(RoundCard::FamilyGrowthNoRoom);
    // URGENT_WISH is neither used nor occupied.
    assert!(
        urgent_is_legal(&s),
        "unoccupied Urgent Wish is usable by the base rule"
    );
}

/// Re-entering a space the owner's own worker occupies is the base rule's
/// double use; C129 covers another player only.
#[test]
fn c129_own_occupant_not_allowed() {
    let mut s = Scenario::new(3);
    c129_owner_setup(&mut s, 12);
    commit_occupant(&mut s, URGENT_WISH, 0); // P0 (the owner) occupies it
    assert!(
        !urgent_is_legal(&s),
        "owner's own occupant blocks C129 sharing"
    );
}

/// The occupant must be the other player's FIRST person placed that round;
/// a 2nd/3rd+ person blocks sharing.
#[test]
fn c129_other_second_person_not_allowed() {
    let mut s = Scenario::new(3);
    c129_owner_setup(&mut s, 12);
    s.game.public.workers_placed[1] = 1; // P1 placed the first person elsewhere.
    commit_occupant(&mut s, URGENT_WISH, 1);
    assert!(
        !urgent_is_legal(&s),
        "only the occupant's first person of the round qualifies"
    );
}

/// Without C129 played, an occupied Urgent Wish for Children space cannot be
/// shared.
#[test]
fn c129_card_not_played_not_allowed() {
    let mut s = Scenario::new(3);
    s.set_round(12).set_family(0, 1).set_rooms(0, 3);
    s.game.public.active_player = 0;
    occupy_urgent_by_p1_first(&mut s);
    // No C129 played.
    assert!(
        !urgent_is_legal(&s),
        "without C129, occupied Urgent Wish is not shareable"
    );
}

/// C129 is limited to Urgent Wish for Children; it does not cover Basic Wish
/// for Children (FamilyGrowthWithRoom), which A026 covers instead.
#[test]
fn c129_other_wish_space_not_allowed() {
    let mut s = Scenario::new(3);
    c129_owner_setup(&mut s, 12);
    occupy_basic_by_p1_first(&mut s); // BASIC_WISH occupied by P1
    assert!(
        !s.game.legal_spaces().contains(&BASIC_WISH),
        "C129 covers only Urgent Wish for Children, not Basic Wish"
    );
}

/// A026 covers FamilyGrowthWithRoom only and C129 covers FamilyGrowthNoRoom
/// only; the two sharing rules are independent and C129 still permits Urgent
/// Wish for Children sharing.
#[test]
fn c129_with_a026_still_allows_urgent() {
    let mut s = Scenario::new(3);
    c129_owner_setup(&mut s, 12);
    s.place_played_card(0, "A026");
    occupy_urgent_by_p1_first(&mut s);
    assert!(urgent_is_legal(&s), "C129 sharing is independent of A026");
}

/// C129 is eligible only at 3-4 players (deck C 127-147 rule), so it is not
/// in the 2-player card pool.
#[test]
fn c129_two_player_not_eligible() {
    let set = card_set_for_game(2, true);
    assert!(
        set.definition("C129").is_none(),
        "C129 (MinimumPlayers(3)) is not in the 2-player card pool"
    );
}
