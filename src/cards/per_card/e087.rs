// E087 改築名人 (Master Renovator) - per-card definition (Issue #2420).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (ledger `card_text` in data/bga-card-base-ledger.csv, read in
// our own words): occupation, no play cost, 0 printed points, stays in the
// played area. At the end of the work phase in rounds 7 and 9 ONLY, the owner
// MAY perform a Renovate action without placing a person, and that one
// renovation is one building resource cheaper (owner chooses the material or reed).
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
// cheaper, owner selects material or reed — use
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
// Keep the existing partial implementation status until genuine acceptance evidence.

use crate::cards::{CardDefinition, CardKind, PostPlayDestination};
use crate::model::Game;
use crate::pending::{Continuation, PendingDecision, PendingKind};
use crate::work_phase_end_triggers::{E087RenovationChoice, FreeWorkPhaseEndAction, RenovationCostDiscount};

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

/// The same explicit payment simulation is used for eligibility, UI quote and
/// authoritative settlement. The E123 pile is quoted separately from stock.
pub(crate) fn payment_options(game: &Game, owner: usize) -> Vec<serde_json::Value> {
    use crate::card_stack::{CardStackKey, CardStackToken};
    let Some(player) = game.public.players.get(owner) else {
        return vec![];
    };
    let key = CardStackKey {
        player: owner,
        card_id: "E123".into(),
    };
    use crate::model::House;
    [House::Clay, House::Stone]
        .into_iter()
        .flat_map(|target| {
            [
                E087RenovationChoice::Material,
                E087RenovationChoice::Reed,
                E087RenovationChoice::NoResourceCost,
            ]
            .into_iter()
            .map(move |choice| (target, choice))
        })
        .filter_map(|(target, choice)| {
            let mut stacks = game.public.card_stacks.clone();
            let (house, after) = crate::engine::e087_renovation_quote(player, choice, target, &mut stacks)?;
            let stock: Vec<_> = crate::returning_home::ALL_GOODS
                .into_iter()
                .filter_map(|good| {
                    let amount = player.supply.get(good).saturating_sub(after.get(good));
                    (amount > 0).then(|| serde_json::json!({"good":good,"amount":amount}))
                })
                .collect();
            let pile: Vec<_> = crate::returning_home::ALL_GOODS
                .into_iter()
                .filter_map(|good| {
                    let token = CardStackToken::Good(good);
                    // E123 is an ordered pile: CardStack::count only counts
                    // Multiset stacks, so it would hide every actual pop.
                    let count = |registry: &crate::card_stack::CardStackRegistry| {
                        registry.get(&key).map_or(0, |pile| {
                            pile.items.iter().filter(|item| **item == token).count()
                        })
                    };
                    let amount = count(&game.public.card_stacks).saturating_sub(count(&stacks));
                    (amount > 0).then(|| serde_json::json!({"good":good,"amount":amount}))
                })
                .collect();
            Some(serde_json::json!({"choice":choice,"target_house":house,"stock":stock,"e123_pile":pile}))
        })
        .collect()
}

pub(crate) fn is_offer(pending: &PendingDecision) -> bool {
    matches!(
        &pending.kind,
        PendingKind::WorkPhaseEndOptionalAction {
            source_card,
            action: FreeWorkPhaseEndAction::Renovate { .. },
        } if source_card == ID
    ) && matches!(pending.continuation, Continuation::AfterWorkPhaseRooms)
}

pub(crate) fn is_order_offer(pending: &PendingDecision) -> bool {
    matches!(&pending.kind, PendingKind::Custom { source_card, payload }
        if source_card == ID && payload["type"] == "e087_d130_order")
        && matches!(pending.continuation, Continuation::AfterWorkPhaseRooms)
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
    if payment_options(game, owner).is_empty() {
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

/// The existing D130 single-offer form stays byte-identical when E087 does
/// not share the phase. Only a real simultaneous pair carries this queue.
pub(crate) fn next_end_offer(game: &mut Game, mut remaining: Vec<String>) -> Option<PendingDecision> {
    while !remaining.is_empty() {
        let card = remaining.remove(0);
        let offered = if card == "D130" {
            crate::cards::per_card_generated::d130::eligible_owner(game)
                .and_then(|owner| crate::cards::per_card_generated::d130::offer(game, owner))
        } else if card == "E087" {
            eligible_owner(game).and_then(|owner| offer(game, owner))
        } else {
            None
        };
        if let Some(mut decision) = offered {
            if !remaining.is_empty() {
                decision.context["e087_remaining"] = serde_json::json!(remaining);
            }
            return Some(decision);
        }
    }
    None
}

pub(crate) fn first_end_offer(
    game: &mut Game,
    carpenter: Option<usize>,
    renovator: Option<usize>,
) -> Option<PendingDecision> {
    match (carpenter, renovator) {
        (None, None) => None,
        (Some(owner), None) => crate::cards::per_card_generated::d130::offer(game, owner),
        (None, Some(owner)) => offer(game, owner),
        (Some(a), Some(b)) if a == b => {
            let saved_id = game.next_decision_id;
            let d130_can = crate::cards::per_card_generated::d130::offer(game, a).is_some();
            game.next_decision_id = saved_id;
            let e087_can = !payment_options(game, b).is_empty();
            match (d130_can, e087_can) {
                (true, true) => {
                    let payload =
                        serde_json::json!({"type":"e087_d130_order","cards":["D130","E087"]});
                    let mut decision = PendingDecision::new(
                        game.next_decision_id,
                        a,
                        PendingKind::Custom { source_card: ID.into(), payload: payload.clone() },
                        game.state_hash(),
                        payload,
                    );
                    game.next_decision_id += 1;
                    decision.continuation = Continuation::AfterWorkPhaseRooms;
                    Some(decision)
                }
                (true, false) => next_end_offer(game, vec!["D130".into(), "E087".into()]),
                (false, true) => next_end_offer(game, vec!["E087".into(), "D130".into()]),
                (false, false) => None,
            }
        }
        (Some(a), Some(b)) => {
            let seats = game.public.players.len();
            let start = game.public.start_player;
            let rank = |seat| (seat + seats - start) % seats;
            let ids = if rank(a) < rank(b) { ["D130", "E087"] } else { ["E087", "D130"] };
            next_end_offer(game, ids.into_iter().map(str::to_owned).collect())
        }
    }
}

pub(crate) fn remaining_after(
    pending: &PendingDecision,
    answer: &crate::pending::PendingResolution,
) -> Result<Vec<String>, String> {
    if is_order_offer(pending) {
        let crate::pending::PendingResolution::Custom { payload } = answer else {
            return Err("E087/D130 order answer is missing".into());
        };
        let first = payload["first"].as_str().ok_or("missing first card")?;
        let ids = match first {
            "D130" => ["D130", "E087"],
            "E087" => ["E087", "D130"],
            _ => return Err("invalid E087/D130 order selection".into()),
        };
        return Ok(ids.into_iter().map(str::to_owned).collect());
    }
    let Some(remaining) = pending.context.get("e087_remaining") else {
        return Ok(vec![]);
    };
    let ids: Vec<String> = serde_json::from_value(remaining.clone()).map_err(|e| e.to_string())?;
    if ids.len() > 1 || ids.iter().any(|id| !matches!(id.as_str(), "D130" | "E087")) {
        return Err("invalid E087/D130 remaining queue".into());
    }
    Ok(ids)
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

    #[test]
    fn e087_c013_direct_stone_discount_keeps_ordinary_clay_target() {
        // Focused quote test: fixture state, not a genuine saved-game trace.
        let mut game = scenario();
        let player = &mut game.public.players[1];
        let extra: Vec<_> = player.farm.iter().enumerate()
            .filter(|(_, cell)| matches!(cell.tile, crate::model::Tile::Empty))
            .map(|(i, _)| i)
            .take(3)
            .collect();
        for i in extra {
            player.farm[i].tile = crate::model::Tile::Room;
        }
        assert_eq!(player.rooms(), 5);
        player.first_renovation_stone = Some(crate::model::FirstRenovationStoneDiscount {
            min_wooden_rooms: 5,
            discount: 2,
            direct_to_stone: true,
        });
        player.supply.clay = 5;
        player.supply.reed = 1;
        player.supply.stone = 0;
        let clay_only = payment_options(&game, 1);
        assert_eq!(clay_only.len(), 2);
        assert!(clay_only.iter().all(|option| option["target_house"] == "clay"));
        game.public.players[1].supply.stone = 3;
        let both = payment_options(&game, 1);
        assert_eq!(both.len(), 4);
        for (target, choice, amount) in [
            (House::Clay, E087RenovationChoice::Material, 4),
            (House::Clay, E087RenovationChoice::Reed, 5),
            (House::Stone, E087RenovationChoice::Material, 2),
            (House::Stone, E087RenovationChoice::Reed, 3),
        ] {
            let mut branch = game.clone();
            let player = &mut branch.public.players[1];
            crate::engine::settle_e087_renovation(
                player, choice, Some(target), &mut branch.public.card_stacks,
            ).unwrap();
            assert_eq!(player.house, target);
            if target == House::Clay {
                assert_eq!(player.supply.clay, 5 - amount);
            } else {
                assert_eq!(player.supply.stone, 3 - amount);
            }
        }
    }

    #[test]
    fn e087_d130_same_owner_skips_order_prompt_when_one_or_neither_payable() {
        // Neither payable: no phantom order decision and next_decision_id unchanged.
        let mut none_game = scenario();
        none_game.public.round = 7;
        let p = &mut none_game.public.players[1];
        p.played_cards.push("D130".into());
        p.house = House::Stone;
        p.supply.wood = 0;
        p.supply.stone = 0;
        let saved_id = none_game.next_decision_id;
        assert!(none_game.pause_at_night_school().unwrap().is_none());
        assert_eq!(none_game.next_decision_id, saved_id);

        // Only D130 payable: stone room costs 5 stone + 2 reed; keeps E087 queued.
        let mut d130_only = scenario();
        d130_only.public.round = 7;
        let p = &mut d130_only.public.players[1];
        p.played_cards.push("D130".into());
        p.house = House::Stone;
        p.supply.wood = 0;
        p.supply.stone = 5;
        p.supply.reed = 2;
        let pending = take_offer(&mut d130_only);
        assert!(matches!(
            &pending.kind,
            PendingKind::BuildRooms { source_card, .. } if source_card == "D130"
        ));
        assert_eq!(pending.context["e087_remaining"], serde_json::json!(["E087"]));

        // Only E087 payable: offers E087 directly while keeping D130 queued.
        let mut e087_only = scenario();
        e087_only.public.round = 7;
        let p = &mut e087_only.public.players[1];
        p.played_cards.push("D130".into());
        p.supply.wood = 0;
        p.supply.clay = 2;
        p.supply.reed = 1;
        let pending = take_offer(&mut e087_only);
        assert!(is_offer(&pending));
        assert_eq!(pending.context["e087_remaining"], serde_json::json!(["D130"]));

        // Both payable: keeps the simultaneous order prompt.
        let mut both = scenario();
        both.public.round = 7;
        let p = &mut both.public.players[1];
        p.played_cards.push("D130".into());
        p.supply.wood = 5;
        p.supply.clay = 2;
        p.supply.reed = 2;
        let pending = take_offer(&mut both);
        assert!(is_order_offer(&pending));
    }

    #[test]
    fn e087_d130_same_owner_e087_unlocks_clay_room_d130() {
        let mut game = scenario();
        game.public.round = 7;
        let p = &mut game.public.players[1];
        p.played_cards.push("D130".into());
        p.house = House::Wood;
        p.supply.wood = 0;
        p.supply.clay = 7;
        p.supply.reed = 3;
        p.supply.stone = 0;
        let pending = take_offer(&mut game);
        assert!(is_offer(&pending));
        assert_eq!(pending.context["e087_remaining"], serde_json::json!(["D130"]));
        let Transition::Paused(next) = game
            .resolve_pending_and_resume(PendingResolution::E087Renovation {
                choice: E087RenovationChoice::Material,
                target_house: Some(House::Clay),
                manual: false,
            })
            .unwrap()
        else {
            panic!("renovating to clay must reopen the queued D130 room offer");
        };
        assert!(matches!(
            &next.kind,
            PendingKind::BuildRooms { source_card, .. } if source_card == "D130"
        ));
        assert_eq!(game.public.players[1].house, House::Clay);
        assert_eq!(game.public.players[1].supply.clay, 6);
        assert_eq!(game.public.players[1].supply.reed, 2);
    }

    #[test]
    fn e087_d130_same_owner_d130_unlocks_c013_stone_e087() {
        let mut game = scenario();
        game.public.round = 7;
        let p = &mut game.public.players[1];
        p.played_cards.push("D130".into());
        p.house = House::Wood;
        for _ in 0..2 {
            let site = crate::engine::room_build_candidates(p)[0];
            p.farm[site].tile = crate::model::Tile::Room;
        }
        assert_eq!(p.rooms(), 4);
        p.first_renovation_stone = Some(crate::model::FirstRenovationStoneDiscount {
            min_wooden_rooms: 5,
            discount: 2,
            direct_to_stone: true,
        });
        p.supply.wood = 5;
        p.supply.clay = 0;
        p.supply.stone = 3;
        p.supply.reed = 3;
        let pending = take_offer(&mut game);
        let PendingKind::BuildRooms {
            source_card,
            default_sites,
            ..
        } = pending.kind
        else {
            panic!("expected D130 room offer before C013 stone E087");
        };
        assert_eq!(source_card, "D130");
        assert_eq!(pending.context["e087_remaining"], serde_json::json!(["E087"]));
        let Transition::Paused(next) = game
            .resolve_pending_and_resume(PendingResolution::WorkPhaseRoomsManual {
                sites: vec![default_sites[0]],
                wood_sites: vec![],
            })
            .unwrap()
        else {
            panic!("building the 5th wood room must reopen queued E087 for C013 stone");
        };
        assert!(is_offer(&next));
        assert_eq!(game.public.players[1].rooms(), 5);
        let options = payment_options(&game, 1);
        assert_eq!(options.len(), 2);
        assert!(options.iter().all(|option| option["target_house"] == "stone"));
    }

    #[test]
    fn e087_d121_c122_and_d081_offer_exact_zero_cost_discount() {
        let mut game = scenario();
        let p = &mut game.public.players[1];
        p.played_cards.push("D121".into());
        p.played_cards.push("C122".into());
        p.supply.clay = 0;
        p.supply.reed = 0;
        let reed_only = payment_options(&game, 1);
        assert_eq!(reed_only.len(), 1);
        assert_eq!(reed_only[0]["choice"], "reed");
        assert_eq!(reed_only[0]["target_house"], "clay");
        assert_eq!(reed_only[0]["stock"], serde_json::json!([]));
        assert_eq!(reed_only[0]["e123_pile"], serde_json::json!([]));

        game.public.players[1].renovation_reed_discount = 1;
        let free = payment_options(&game, 1);
        assert_eq!(free.len(), 1);
        assert_eq!(free[0]["choice"], "no_resource_cost");
        assert_eq!(free[0]["target_house"], "clay");
        assert_eq!(free[0]["stock"], serde_json::json!([]));
        assert_eq!(free[0]["e123_pile"], serde_json::json!([]));
        let player = &mut game.public.players[1];
        crate::engine::settle_e087_renovation(
            player,
            E087RenovationChoice::NoResourceCost,
            Some(House::Clay),
            &mut game.public.card_stacks,
        )
        .unwrap();
        assert_eq!(player.house, House::Clay);
        assert_eq!(player.supply.clay, 0);
        assert_eq!(player.supply.reed, 0);
    }

    #[test]
    fn e087_renovation_forbidden_offers_nothing_and_decline_rejects_target() {
        let mut forbidden = scenario();
        forbidden.public.round = 7;
        forbidden.public.players[1].renovation_forbidden = true;
        assert!(forbidden.pause_at_night_school().unwrap().is_none());

        let mut game = scenario();
        let err = crate::engine::settle_e087_renovation(
            &mut game.public.players[1],
            E087RenovationChoice::Decline,
            Some(House::Clay),
            &mut game.public.card_stacks,
        );
        assert!(err.is_err());
    }
}
