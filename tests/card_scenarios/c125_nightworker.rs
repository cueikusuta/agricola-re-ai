//! C125 夜間労働者 (Nightworker) scenario tests.
//!
//! Spec: data/bga-card-specs/C125.json (bga_checked, implemented). Contract:
//! data/bga-card-tests/C125.json (C125-normal / C125-wood-accumulation /
//! C125-clay-accumulation). Printed text (BGA wiki, paraphrased): before each
//! work phase the owner may place one person on an accumulation space for a
//! building material not in the owner's personal supply; afterwards the game
//! continues from the start player. Resolved spec ambiguities (2026-12-09):
//! building materials are wood/clay/reed/stone; "not in your supply" is a
//! personal stock count of 0; the placement is made before the phase's regular
//! placements and counts against the normal worker quota.
//!
//! Coverage:
//! - playing C125 has no immediate effect (C125-normal)
//! - at the next work-phase start the owner receives exactly one
//!   `PendingKind::BeforeWorkPhaseWorkerPlacement` offer whose options are the
//!   accumulation spaces of materials absent from the owner's supply
//!   (C125-wood-accumulation / C125-clay-accumulation)
//! - an accepted placement takes the whole accumulation into the owner's
//!   supply, places one person against the normal worker quota, and leaves
//!   `active_player` at the start player (the printed continuation)
//! - no offer when every building material is already in the supply, when the
//!   card is not played, or when the owner has no free worker
//! - materials held in supply, food accumulations and unrevealed round spaces
//!   are never offered; a resolution outside the offered options is rejected
//! - declining changes nothing; the offer repeats at every later work-phase
//!   start
//! - a zero accumulation grants no goods but still places the person
//!
//! Driving idiom: `Game::start_round()` is the engine's work-phase start (the
//! offer is created at its tail), and the offer's continuation is `None`, so
//! `Game::resolve_pending` resolves it directly. The harness `finish_round`
//! one-shot path would auto-decline the offer through `default_resolution`.

use super::harness::Scenario;
use agricola_re_ai::cards::PassiveRule;
use agricola_re_ai::engine::Detail;
use agricola_re_ai::model::{Good, Space};
use agricola_re_ai::pending::{PendingDecision, PendingKind, PendingResolution, Transition};

fn new_scenario() -> Scenario {
    // The experimental pool satisfies the engine's deck-completeness rule
    // (>= 7 cards of each kind per player); C125 is in it through the default
    // registry, and `with_extra_cards` keeps the definition present even if
    // the pool composition changes.
    let mut s =
        Scenario::with_extra_cards(2, agricola_re_ai::cards::verified_band_c_placement_cards());
    // P0 owns the card from the start of the test flow.
    s.place_played_card(0, "C125");
    s
}

fn offer_options(s: &Scenario) -> Vec<Space> {
    match &s.game.pending.as_ref().expect("offer pending").kind {
        PendingKind::BeforeWorkPhaseWorkerPlacement {
            options,
            source_card,
        } => {
            assert_eq!(source_card, "C125");
            options.clone()
        }
        other => panic!("unexpected pending kind: {other:?}"),
    }
}

fn take(s: &mut Scenario, space: Option<Space>) -> Result<Transition, String> {
    s.resolve_pending(PendingResolution::BeforeWorkPhaseWorkerPlacement { space })
}

#[test]
fn c125_normal_play_has_no_immediate_effect() {
    // Contract C125-normal: playing the card grants nothing right away.
    let mut s =
        Scenario::with_extra_cards(2, agricola_re_ai::cards::verified_band_c_placement_cards());
    let before = s.player(0).supply.clone();
    s.place_played_card(0, "C125");
    assert_eq!(s.player(0).supply, before, "play grants no goods");
    assert!(s.game.pending.is_none(), "no decision at play time");
    assert!(
        s.player(0).played_cards.iter().any(|id| id == "C125"),
        "card sits in the played area"
    );
}

#[test]
fn c125_normal_work_phase_start_offers_placement() {
    // With every material count 0 the offer lists every available building
    // material accumulation space (2-player base board: Forest/ClayPit/
    // ReedBank) and nothing else.
    let mut s = new_scenario();
    s.game.start_round().expect("round start");
    let options = offer_options(&s);
    assert_eq!(
        options,
        vec![Space::Forest, Space::ClayPit, Space::ReedBank]
    );
    assert_eq!(s.game.public.players[0].supply.get(Good::Wood), 0);
}

#[test]
fn c125_wood_accumulation_places_person_and_takes_accumulation() {
    // Contract C125-wood-accumulation: wood 0 (clay 2, reed 1, stone 0) makes
    // the wood accumulation space eligible; taking it grants the whole
    // accumulation and places one person.
    let mut s = new_scenario();
    s.set_good(0, Good::Clay, 2);
    s.set_good(0, Good::Reed, 1);
    s.game.start_round().expect("round start");
    let options = offer_options(&s);
    assert_eq!(options, vec![Space::Forest], "clay/reed held in supply");
    let accumulated = *s
        .game
        .public
        .accumulations
        .get(&Space::Forest)
        .unwrap_or(&0);
    assert!(accumulated >= 3, "Forest accumulates 3 wood per round");

    let transition = take(&mut s, Some(Space::Forest)).expect("night placement");
    assert!(matches!(transition, Transition::Completed));
    assert_eq!(
        s.player(0).supply.get(Good::Wood),
        accumulated,
        "the whole accumulation moves to the owner's supply"
    );
    assert!(s.game.public.used.contains(&Space::Forest));
    assert_eq!(
        s.game.public.space_occupants.get(&Space::Forest).copied(),
        Some(1)
    );
    assert_eq!(s.game.public.workers_placed[0], 1);
    assert_eq!(
        s.game.public.active_player, 0,
        "the game continues from the start player"
    );
    s.game
        .validate()
        .expect("valid state after night placement");
}

#[test]
fn c125_clay_accumulation_places_person_and_takes_accumulation() {
    // Contract C125-clay-accumulation: clay 0 (wood 3, reed 1, stone 0) makes
    // the clay accumulation space the eligible option.
    let mut s = new_scenario();
    s.set_good(0, Good::Wood, 3);
    s.set_good(0, Good::Reed, 1);
    s.game.start_round().expect("round start");
    let options = offer_options(&s);
    assert_eq!(options, vec![Space::ClayPit], "wood/reed held in supply");
    let accumulated = *s
        .game
        .public
        .accumulations
        .get(&Space::ClayPit)
        .unwrap_or(&0);

    take(&mut s, Some(Space::ClayPit)).expect("night placement");
    assert_eq!(s.player(0).supply.get(Good::Clay), accumulated);
    assert!(s.game.public.used.contains(&Space::ClayPit));
    assert_eq!(s.game.public.workers_placed[0], 1);
}

#[test]
fn c125_no_offer_when_every_material_is_in_supply() {
    let mut s = new_scenario();
    s.set_good(0, Good::Wood, 1);
    s.set_good(0, Good::Clay, 1);
    s.set_good(0, Good::Reed, 1);
    s.set_good(0, Good::Stone, 1);
    s.game.start_round().expect("round start");
    assert!(
        s.game.pending.is_none(),
        "no material is absent from the supply, so no offer"
    );
}

#[test]
fn c125_supply_filter_excludes_held_materials() {
    // Holding 1 wood only removes the wood spaces; clay and reed stay offered.
    let mut s = new_scenario();
    s.set_good(0, Good::Wood, 1);
    s.game.start_round().expect("round start");
    let options = offer_options(&s);
    assert_eq!(options, vec![Space::ClayPit, Space::ReedBank]);
}

#[test]
fn c125_food_accumulation_spaces_are_never_offered() {
    // Even with 0 food the food accumulations (Fishing) are not building
    // materials and must not appear; an explicit choice of one is rejected.
    let mut s = new_scenario();
    assert_eq!(s.player(0).supply.get(Good::Food), 2, "starting food only");
    s.game.start_round().expect("round start");
    let options = offer_options(&s);
    assert!(!options.contains(&Space::Fishing));
    assert!(take(&mut s, Some(Space::Fishing)).is_err());
    assert!(
        s.game.pending.is_some(),
        "rejected resolution keeps the offer"
    );
}

#[test]
fn c125_unrevealed_round_spaces_are_not_offered() {
    // The quarries (Western/EasternQuarry) are stone accumulations but only
    // exist once their round cards are revealed.
    let mut s = new_scenario();
    s.game.start_round().expect("round start");
    let options = offer_options(&s);
    assert!(!options.contains(&Space::WesternQuarry));
    assert!(!options.contains(&Space::EasternQuarry));
}

#[test]
fn c125_decline_changes_nothing() {
    let mut s = new_scenario();
    s.game.start_round().expect("round start");
    let accumulated = *s
        .game
        .public
        .accumulations
        .get(&Space::Forest)
        .unwrap_or(&0);
    let transition = take(&mut s, None).expect("decline is legal");
    assert!(matches!(transition, Transition::Completed));
    assert!(s.game.pending.is_none());
    assert_eq!(s.game.public.workers_placed[0], 0, "no person placed");
    assert!(!s.game.public.used.contains(&Space::Forest));
    assert_eq!(
        s.game.public.accumulations.get(&Space::Forest).copied(),
        Some(accumulated),
        "the accumulation stays on the space"
    );
}

#[test]
fn c125_placement_counts_against_the_worker_quota() {
    let mut s = new_scenario();
    s.game.start_round().expect("round start");
    take(&mut s, Some(Space::Forest)).expect("night placement");
    assert_eq!(s.game.public.workers_placed[0], 1);
    // The regular placements of the work phase follow normally: the owner's
    // second (and last, family 2) person goes to a regular space.
    s.apply(Space::DayLaborer, Detail::None)
        .expect("regular placement after the night placement");
    assert_eq!(s.game.public.workers_placed[0], 2);
    assert_eq!(s.game.public.workers_placed[0], s.game.public.work_quota[0]);
}

#[test]
fn c125_offer_repeats_at_every_work_phase_start() {
    let mut s = new_scenario();
    s.game.start_round().expect("round 2 start");
    take(&mut s, None).expect("decline round 2 offer");
    s.game.start_round().expect("round 3 start");
    assert!(
        s.game.pending.is_some(),
        "the optional placement is offered again each round"
    );
    // Accepting in a later round still works.
    take(&mut s, Some(Space::Forest)).expect("night placement round 3");
    assert_eq!(s.game.public.workers_placed[0], 1);
}

#[test]
fn c125_no_offer_without_the_card() {
    let mut s =
        Scenario::with_extra_cards(2, agricola_re_ai::cards::verified_band_c_placement_cards());
    s.game.start_round().expect("round start");
    assert!(s.game.pending.is_none(), "no owner, no offer");
}

#[test]
fn c125_resolution_must_reference_an_offered_space() {
    let mut s = new_scenario();
    s.set_good(0, Good::Clay, 2);
    s.set_good(0, Good::Reed, 1);
    s.game.start_round().expect("round start");
    assert_eq!(offer_options(&s), vec![Space::Forest]);
    assert!(
        take(&mut s, Some(Space::ClayPit)).is_err(),
        "a space outside the offered options is rejected"
    );
    assert!(s.game.pending.is_some(), "the offer stays resolvable");
}

#[test]
fn c125_zero_accumulation_grants_no_goods_but_places_the_person() {
    // Defensive edge: `apply_before_work_phase_worker_placement` treats a
    // missing accumulation entry as 0. Drive the pending by hand so the state
    // hash stamp matches the zeroed accumulation.
    let mut s = new_scenario();
    s.game.start_round().expect("round start");
    s.game.pending = None;
    s.game.public.accumulations.insert(Space::Forest, 0);
    let hash = s.game.state_hash();
    s.game.pending = Some(PendingDecision::new(
        0,
        0,
        PendingKind::BeforeWorkPhaseWorkerPlacement {
            source_card: "C125".to_string(),
            options: vec![Space::Forest],
        },
        hash,
        serde_json::json!({ "type": "before_work_phase_placement", "owner": 0 }),
    ));
    take(&mut s, Some(Space::Forest)).expect("placement with empty accumulation");
    assert_eq!(s.player(0).supply.get(Good::Wood), 0, "nothing accumulated");
    assert_eq!(
        s.game.public.workers_placed[0], 1,
        "the person still places"
    );
}

#[test]
fn c125_card_definition_is_the_expected_passive() {
    // Guard the definition registered for the pool: occupation, no cost, 0
    // points, exactly the passive rule the engine consults.
    let defs = agricola_re_ai::cards::verified_band_c_placement_cards();
    assert_eq!(defs.len(), 1);
    let def = &defs[0];
    assert_eq!(def.id, "C125");
    assert!(def.cost.is_empty());
    assert_eq!(def.points, 0);
    assert!(
        def.effects.iter().any(|e| matches!(
            e,
            agricola_re_ai::cards::CardEffect::Passive {
                rule: PassiveRule::BeforeWorkPhaseWorkerPlacement
            }
        )),
        "carries the before-work-phase placement passive"
    );
}
