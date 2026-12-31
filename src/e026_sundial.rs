// E026 日時計 (Sundial): optional whole "Sow" action at the end of the work
// phase in rounds 7 and 9 without placing a person
// (data/bga-card-specs/E026.json: trigger `after_work_phase`, `round_in`
// [7, 9], `grant_action` sow, `optional: true`). The CardDefinition lives in
// src/cards/band_e.rs; this module owns the work-phase-end offer that the
// boundary (`engine::pause_at_night_school` / `resume_after_work_phase_rooms`)
// schedules for every owner in turn order with the
// `Continuation::AfterWorkPhaseRooms` continuation, mirroring E087.

use crate::model::{Game, Tile};
use crate::pending::{Continuation, PendingDecision, PendingKind};

pub(crate) const ID: &str = "E026";
pub(crate) const MAX_PLANTINGS: u32 = 2;
pub(crate) const ALLOW_BAKE: bool = true;

/// Rounds 7 and 9 ONLY (never the closed range 7..=9; round 8 never fires).
pub(crate) fn active_round(round: u8) -> bool {
    matches!(round, 7 | 9)
}

fn owner_can_act(game: &Game, owner: usize) -> bool {
    let Some(player) = game.public.players.get(owner) else {
        return false;
    };
    let empty_field = player.farm.iter().any(|cell| {
        matches!(
            cell.tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        )
    });
    let has_seed = player.supply.grain > 0 || player.supply.vegetable > 0;
    let can_plant = empty_field && has_seed;
    // The printed full "Sow" action includes the optional Bake Bread half:
    // an owner with grain and an oven can still take the action to bake.
    let can_bake = ALLOW_BAKE && crate::engine::can_bake_registered(&game.card_set, player);
    can_plant || can_bake
}

/// Every E026 owner who may take the work-phase-end sow right now, in turn
/// order starting from the round's start player.
pub(crate) fn eligible_owners(game: &Game) -> Vec<usize> {
    if !active_round(game.public.round) {
        return Vec::new();
    }
    let count = game.public.players.len();
    if count == 0 {
        return Vec::new();
    }
    let start = game.public.start_player % count;
    (0..count)
        .map(|offset| (start + offset) % count)
        .filter(|&owner| {
            game.public.players[owner]
                .played_cards
                .iter()
                .any(|id| id == ID)
                && owner_can_act(game, owner)
        })
        .collect()
}

pub(crate) fn is_offer(pending: &PendingDecision) -> bool {
    matches!(&pending.kind, PendingKind::WorkPhaseEndSowOffer { source_card, .. } if source_card == ID)
        && matches!(pending.continuation, Continuation::AfterWorkPhaseRooms)
}

/// Builds the optional end-of-work-phase sow offer for `owner`.
///
/// Returns `None` when the owner cannot perform the printed action right now
/// (no empty plowed field with a seed for planting and no grain oven for
/// baking): the printed 「できる」 is optional, but an impossible action is not
/// offered (the E087/A023 gate).
pub(crate) fn offer(game: &mut Game, owner: usize) -> Option<PendingDecision> {
    if !active_round(game.public.round) || !owner_can_act(game, owner) {
        return None;
    }
    if !game
        .public
        .players
        .get(owner)?
        .played_cards
        .iter()
        .any(|id| id == ID)
    {
        return None;
    }
    let kind = PendingKind::WorkPhaseEndSowOffer {
        source_card: ID.to_owned(),
        max_plantings: MAX_PLANTINGS,
        allow_bake: ALLOW_BAKE,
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

/// Opens the next offerable owner in `queue` (turn order). Remaining owners
/// ride in `context["e026_queue"]` so the `AfterWorkPhaseRooms` continuation
/// offers each of them sequentially.
pub(crate) fn next_offer(game: &mut Game, mut queue: Vec<usize>) -> Option<PendingDecision> {
    while !queue.is_empty() {
        let owner = queue.remove(0);
        if let Some(mut decision) = offer(game, owner) {
            if !queue.is_empty() {
                decision.context["e026_queue"] = serde_json::json!(queue);
            }
            return Some(decision);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::card_set_for_game;
    use crate::engine::{BakeAllocation, Detail, Plant};
    use crate::model::{Config, Crop, Improvement, Tile};
    use crate::pending::{PendingResolution, Transition};

    fn scenario() -> Game {
        let mut game = Game::with_cards(
            Config {
                players: 3,
                seed: 2600,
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
        player.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        player.farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        player.supply.grain = 2;
        game.public.used_by_player = vec![Default::default(); 3];
        game.public.workers_placed = game.public.work_quota.clone();
        game
    }

    fn take_offer(game: &mut Game) -> PendingDecision {
        let Some(Transition::Paused(pending)) = game.pause_at_night_school().unwrap() else {
            panic!("E026 owner must receive the work-phase-end sow offer");
        };
        *pending
    }

    #[test]
    fn e026_definition_is_registered_with_the_round_set() {
        let set = crate::cards::card_set_full_catalog();
        let definition = set.definition(ID).expect("E026 registered");
        assert!(definition.effects.iter().any(|effect| matches!(
            effect,
            crate::cards::CardEffect::WorkPhaseEndOfferSow {
                allowed_rounds: Some(rounds),
                ..
            } if rounds.as_slice() == [7u8, 9]
        )));
    }

    #[test]
    fn e026_round_seven_accept_plants_up_to_two_fields() {
        let mut game = scenario();
        game.public.round = 7;
        game.public.players[1].supply.vegetable = 1;
        let pending = take_offer(&mut game);
        assert_eq!(pending.player, 1);
        assert!(is_offer(&pending));
        assert!(matches!(
            &pending.kind,
            PendingKind::WorkPhaseEndSowOffer {
                max_plantings: 2,
                allow_bake: true,
                ..
            }
        ));
        game.resolve_pending_and_resume(PendingResolution::WorkPhaseEndSow {
            detail: Some(Detail::SowDetailed {
                plantings: vec![
                    Plant {
                        cell: 2,
                        crop: Crop::Grain,
                        extra: false,
                    },
                    Plant {
                        cell: 3,
                        crop: Crop::Vegetable,
                        extra: false,
                    },
                ],
                baking: Vec::new(),
            }),
            manual: true,
        })
        .unwrap();
        let player = &game.public.players[1];
        assert!(matches!(
            player.farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3
            }
        ));
        assert!(matches!(
            player.farm[3].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 2
            }
        ));
        assert_eq!(player.supply.grain, 1);
        assert_eq!(player.supply.vegetable, 0);
        // No person was placed by the granted action.
        assert_eq!(game.public.workers_placed, game.public.work_quota);
    }

    #[test]
    fn e026_round_nine_decline_changes_nothing() {
        let mut game = scenario();
        game.public.round = 9;
        let pending = take_offer(&mut game);
        assert_eq!(pending.player, 1);
        game.resolve_pending_and_resume(PendingResolution::WorkPhaseEndSow {
            detail: None,
            manual: true,
        })
        .unwrap();
        let player = &game.public.players[1];
        assert!(matches!(
            player.farm[2].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        ));
        assert_eq!(player.supply.grain, 2);
    }

    #[test]
    fn e026_round_eight_and_other_rounds_do_not_offer() {
        for round in [6u8, 8, 10] {
            let mut game = scenario();
            game.public.round = round;
            assert!(
                game.pause_at_night_school().unwrap().is_none(),
                "E026 must not offer in round {round}"
            );
        }
    }

    #[test]
    fn e026_does_not_offer_without_a_planting_or_baking_action() {
        let mut game = scenario();
        game.public.round = 7;
        // No seed in supply and no oven: the printed action is impossible.
        game.public.players[1].supply.grain = 0;
        game.public.players[1].supply.vegetable = 0;
        assert!(game.pause_at_night_school().unwrap().is_none());
    }

    #[test]
    fn e026_bake_only_uses_an_owned_oven() {
        let mut game = scenario();
        game.public.round = 7;
        let player = &mut game.public.players[1];
        player.farm[2].tile = Tile::Empty;
        player.farm[3].tile = Tile::Empty;
        player.supply.grain = 1;
        player.improvements.push(Improvement::Fireplace2);
        let before_food = player.supply.food;
        let pending = take_offer(&mut game);
        assert!(is_offer(&pending));
        game.resolve_pending_and_resume(PendingResolution::WorkPhaseEndSow {
            detail: Some(Detail::SowDetailed {
                plantings: Vec::new(),
                baking: vec![BakeAllocation {
                    improvement: Improvement::Fireplace2,
                    grain: 1,
                }],
            }),
            manual: true,
        })
        .unwrap();
        let player = &game.public.players[1];
        assert_eq!(player.supply.grain, 0);
        assert!(player.supply.food > before_food);
    }

    #[test]
    fn e026_rejects_more_than_two_plantings() {
        let mut game = scenario();
        game.public.round = 7;
        game.public.players[1].farm[4].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        let pending = take_offer(&mut game);
        let detail = Detail::SowDetailed {
            plantings: vec![
                Plant {
                    cell: 2,
                    crop: Crop::Grain,
                    extra: false,
                },
                Plant {
                    cell: 3,
                    crop: Crop::Grain,
                    extra: false,
                },
                Plant {
                    cell: 4,
                    crop: Crop::Grain,
                    extra: false,
                },
            ],
            baking: Vec::new(),
        };
        assert!(pending
            .validate_resolution(&PendingResolution::WorkPhaseEndSow {
                detail: Some(detail),
                manual: true,
            })
            .is_err());
    }

    #[test]
    fn e026_multi_owner_offers_each_owner_in_turn_order() {
        let mut game = scenario();
        game.public.round = 9;
        game.public.start_player = 2;
        for seat in [0usize, 2] {
            let player = &mut game.public.players[seat];
            player.played_cards.push(ID.into());
            player.farm[2].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
            player.supply.grain = 1;
        }
        // Turn order from seat 2: seats 2, 0, 1.
        let first = take_offer(&mut game);
        assert_eq!(first.player, 2);
        let Transition::Paused(second) = game
            .resolve_pending_and_resume(PendingResolution::WorkPhaseEndSow {
                detail: None,
                manual: true,
            })
            .unwrap()
        else {
            panic!("the second E026 owner must be offered next");
        };
        assert_eq!(second.player, 0);
        let Transition::Paused(third) = game
            .resolve_pending_and_resume(PendingResolution::WorkPhaseEndSow {
                detail: None,
                manual: true,
            })
            .unwrap()
        else {
            panic!("the third E026 owner must be offered next");
        };
        assert_eq!(third.player, 1);
        game.resolve_pending_and_resume(PendingResolution::WorkPhaseEndSow {
            detail: None,
            manual: true,
        })
        .unwrap();
        assert!(
            game.pending().is_none_or(|pending| !is_offer(pending)),
            "no E026 sow offer may remain after the last owner"
        );
    }
}
