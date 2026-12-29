// E087 改築名人 (Master Renovator) - per-card definition (Issue #2420).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (ledger `card_text` in data/bga-card-base-ledger.csv, read in
// our own words): occupation, no play cost, 0 printed points, stays in the
// played area. At the end of the work phase in rounds 7 and 9 ONLY, the owner
// MAY perform a Renovate action without placing a person, and that one
// renovation is one building resource cheaper (one clay/stone if affordable,
// otherwise one reed).
//
// Cost/prerequisite/points agree between the ledger row (cost `none`,
// prerequisite `none`, printed points 0, `post_play` played_area) and
// data/bga-card-specs/E087.json (`play.cost: []`, `prerequisites: []`,
// `printed_points: 0`, `post_play.destination: played_area`). The round
// window is the SET {7, 9} — never the closed range 7..=9 (Issue #761 fixed
// the E026/E087 gate to rounds 7 and 9 only; round 8 never fires).
//
// Sources (official vs unofficial): no official Lookout card text or ruling
// was consulted for this card. The printed wording above is the ledger's own
// transcription, cross-checked against the third-party (NON-OFFICIAL) BGA
// wiki card page https://agricola.cloudfree.jp/?p=2666 (JA, checked
// 2026-11-20) and the third-party English list
// https://agricola.cloudfree.jp/cardlist_en/ (checked 2026-11-20), both
// recorded in data/bga-card-specs/E087.json (`review.status: bga_checked`,
// `unresolved_fields: []`). The discount semantics — one building resource
// cheaper, material first then reed, saturating at zero — match
// `RenovateCost::DiscountOneBuildingResource` in src/engine/construction.rs.
//
// Wiring: the work-phase boundary handles this action, not the on-play
// dispatcher (the D130 日曜大工 precedent). `eligible_owner` gates on the
// round window {7, 9} and ownership; `offer` builds the optional
// `PendingKind::WorkPhaseEndOptionalAction` carrying
// `FreeWorkPhaseEndAction::Renovate` (the shared vocabulary from
// src/work_phase_end_triggers.rs, Issue #2168 / #2171) with the
// `AfterWorkPhaseRooms` continuation. Accepting executes the renovation
// through `RenovateCost::DiscountOneBuildingResource`; declining is a no-op.
//
// The ledger and the spec keep `implementation_status: not_started` (the
// status flip belongs to the ledger-owning batch step, B168 precedent), so
// this file changes neither record.

use crate::cards::{CardDefinition, CardKind, PostPlayDestination, RenovateCost};
use crate::model::Game;
use crate::pending::{Continuation, PendingDecision, PendingKind};
use crate::work_phase_end_triggers::{FreeWorkPhaseEndAction, RenovationCostDiscount};

const ID: &str = "E087";

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: ID.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        // The work-phase boundary handles this action, not the on-play
        // dispatcher (the D130 pattern).
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// The owner of a played E087 when the round window {7, 9} is active.
///
/// The printed predicate is `Always` (no space occupancy / farmyard /
/// MeetingPlace dependency), so only ownership and the round window gate the
/// offer. Round 8 (and any other round) returns `None`: the offer never fires
/// outside rounds 7 and 9.
pub(crate) fn eligible_owner(game: &Game) -> Option<usize> {
    let owner = game
        .public
        .players
        .iter()
        .position(|p| p.played_cards.iter().any(|id| id == ID))?;
    matches!(game.public.round, 7 | 9).then_some(owner)
}

/// Builds the end-of-work-phase optional renovate offer for `owner`.
///
/// Returns `None` when the discounted renovation is not payable right now
/// (the A023/B128 gate): the printed 「〜できる」 is optional, but an
/// impossible action is not offered. The offered decision carries only the
/// free Renovate action with the one-building-resource discount; the actual
/// payment is applied at resolution time through
/// `RenovateCost::DiscountOneBuildingResource`.
pub(crate) fn offer(game: &mut Game, owner: usize) -> Option<PendingDecision> {
    let player = &game.public.players[owner];
    let payable = crate::engine::can_renovate_with_cost(
        player,
        RenovateCost::DiscountOneBuildingResource,
        None,
    );
    if !payable {
        return None;
    }
    let kind = PendingKind::WorkPhaseEndOptionalAction {
        source_card: ID.to_owned(),
        action: FreeWorkPhaseEndAction::Renovate {
            discount: Some(RenovationCostDiscount {
                primary_building_resource_reduction: 1,
            }),
        },
    };
    let mut decision = PendingDecision::new(
        game.next_decision_id,
        owner,
        kind,
        game.state_hash(),
        serde_json::json!({"card": ID, "optional": true}),
    );
    game.next_decision_id += 1;
    decision.continuation = Continuation::AfterWorkPhaseRooms;
    Some(decision)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::card_set_for_game;
    use crate::model::{Config, House};
    use crate::pending::{PendingResolution, Transition};

    /// A 3-player game with E087 already in player 1's played area, the work
    /// quota filled, and the pre-work-phase returning-home ledger reset so
    /// `pause_at_night_school` runs the boundary. `round` and the house /
    /// supply are tuned per scenario.
    fn scenario() -> Game {
        let mut game = Game::with_cards(
            Config {
                players: 3,
                seed: 2420,
                ..Config::default()
            },
            card_set_for_game(3, true),
        )
        .unwrap();
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != ID);
        }
        game.cards.undealt.retain(|id| id != ID);
        let player = &mut game.public.players[1];
        player.played_cards.push(ID.into());
        player.house = House::Wood;
        player.supply.clay = 10;
        player.supply.reed = 4;
        game.public.used_by_player = vec![Default::default(); 3];
        game.public.workers_placed = game.public.work_quota.clone();
        game
    }

    /// Drives the work-phase-end boundary and returns the pending decision,
    /// panicking when no offer is produced.
    fn take_offer(game: &mut Game) -> PendingDecision {
        let Some(Transition::Paused(pending)) = game.pause_at_night_school().unwrap() else {
            panic!("E087 owner must receive an end-of-work-phase renovate offer");
        };
        assert_eq!(pending.player, 1);
        *pending
    }

    #[test]
    fn e087_definition_is_registered() {
        for count in [2, 3, 4] {
            let set = card_set_for_game(count, true);
            let definition = set.definition(ID).expect("E087 must be in the card set");
            assert_eq!(definition.kind, CardKind::Occupation);
            assert!(definition.cost.is_empty());
            assert_eq!(definition.points, 0);
            assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        }
    }

    #[test]
    fn e087_round7_offer_accept_renovates_one_resource_cheaper() {
        let mut game = scenario();
        game.public.round = 7;
        let pending = take_offer(&mut game);
        let PendingKind::WorkPhaseEndOptionalAction {
            source_card,
            action,
        } = pending.kind
        else {
            panic!("expected a work-phase-end optional action");
        };
        assert_eq!(source_card, ID);
        assert!(matches!(
            action,
            FreeWorkPhaseEndAction::Renovate { .. }
        ));
        // Wood house (2 rooms) -> clay. DiscountOneBuildingResource pays
        // (rooms - 1) clay + 1 reed = 1 clay + 1 reed.
        let before_clay = game.public.players[1].supply.clay;
        let before_reed = game.public.players[1].supply.reed;
        assert_eq!(game.public.players[1].house, House::Wood);
        // Rounds 7 and 9 are harvest rounds, so resolving the offer also runs
        // the auto-harvest; the renovation is applied before that continuation,
        // so the house and the discounted payment are already committed here.
        game.resolve_pending_and_resume(PendingResolution::WorkPhaseEndOptionalAction {
            accepted: true,
        })
        .unwrap();
        let player = &game.public.players[1];
        assert_eq!(player.house, House::Clay);
        assert_eq!(player.supply.clay, before_clay - 1);
        assert_eq!(player.supply.reed, before_reed - 1);
    }

    #[test]
    fn e087_round9_offer_accept_renovates_one_resource_cheaper() {
        let mut game = scenario();
        game.public.round = 9;
        // Clay house (2 rooms) -> stone. Discount pays (rooms - 1) stone + 1 reed.
        game.public.players[1].house = House::Clay;
        game.public.players[1].supply.clay = 0;
        game.public.players[1].supply.stone = 10;
        let pending = take_offer(&mut game);
        assert!(matches!(
            &pending.kind,
            PendingKind::WorkPhaseEndOptionalAction { .. }
        ));
        let before_stone = game.public.players[1].supply.stone;
        let before_reed = game.public.players[1].supply.reed;
        game.resolve_pending_and_resume(PendingResolution::WorkPhaseEndOptionalAction {
            accepted: true,
        })
        .unwrap();
        let player = &game.public.players[1];
        assert_eq!(player.house, House::Stone);
        assert_eq!(player.supply.stone, before_stone - 1);
        assert_eq!(player.supply.reed, before_reed - 1);
    }

    #[test]
    fn e087_round8_does_not_offer() {
        let mut game = scenario();
        game.public.round = 8;
        assert!(game.pause_at_night_school().unwrap().is_none());
        // The house and supply are untouched: no renovation, no discount.
        assert_eq!(game.public.players[1].house, House::Wood);
        assert_eq!(game.public.players[1].supply.clay, 10);
        assert_eq!(game.public.players[1].supply.reed, 4);
    }

    #[test]
    fn e087_round6_does_not_offer() {
        let mut game = scenario();
        game.public.round = 6;
        assert!(game.pause_at_night_school().unwrap().is_none());
        assert_eq!(game.public.players[1].house, House::Wood);
    }

    #[test]
    fn e087_decline_leaves_state_unchanged() {
        let mut game = scenario();
        game.public.round = 7;
        let pending = take_offer(&mut game);
        assert_eq!(pending.player, 1);
        let house = game.public.players[1].house;
        let clay = game.public.players[1].supply.clay;
        let reed = game.public.players[1].supply.reed;
        game.resolve_pending_and_resume(PendingResolution::WorkPhaseEndOptionalAction {
            accepted: false,
        })
        .unwrap();
        let player = &game.public.players[1];
        assert_eq!(player.house, house);
        assert_eq!(player.supply.clay, clay);
        assert_eq!(player.supply.reed, reed);
    }

    #[test]
    fn e087_round7_and_round9_each_offer() {
        // Round 7 offers (covered in detail by the round-7 test); round 9
        // offers independently. Both target rounds are usable.
        let mut r7 = scenario();
        r7.public.round = 7;
        assert!(matches!(
            &take_offer(&mut r7).kind,
            PendingKind::WorkPhaseEndOptionalAction { .. }
        ));

        let mut r9 = scenario();
        r9.public.round = 9;
        r9.public.players[1].house = House::Clay;
        r9.public.players[1].supply.clay = 0;
        r9.public.players[1].supply.stone = 10;
        assert!(matches!(
            &take_offer(&mut r9).kind,
            PendingKind::WorkPhaseEndOptionalAction { .. }
        ));
    }

    #[test]
    fn e087_no_offer_without_card() {
        let mut game = scenario();
        game.public.round = 7;
        game.public.players[1].played_cards.retain(|id| id != ID);
        assert!(game.pause_at_night_school().unwrap().is_none());
    }

    #[test]
    fn e087_no_offer_when_renovation_not_payable() {
        // Stone house is the final house: no renovation target, so the
        // discounted renovation is not payable and no offer is made.
        let mut game = scenario();
        game.public.round = 7;
        game.public.players[1].house = House::Stone;
        assert!(game.pause_at_night_school().unwrap().is_none());
        assert_eq!(game.public.players[1].house, House::Stone);
    }
}
