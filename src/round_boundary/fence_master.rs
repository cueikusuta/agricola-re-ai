//! E088 uses the opening queue for live decisions and the same plan as replay.
use super::{
    Game, Player, RoundBoundaryOffer, RoundBoundaryOfferKind, RoundBoundaryQueue,
    RoundBoundaryResolution, RoundBoundaryStage,
};
use crate::future_delivery_ops::RoundStartPlanChoice;
use crate::model::{House, Tile, FARM_CELLS};

pub(super) fn enqueue(game: &Game, planned: &[usize], queue: &mut RoundBoundaryQueue) {
    let Some(card) = game.card_set.definition("E088") else {
        return;
    };
    let Some(tiers) = card.effects.iter().find_map(|effect| match effect {
        crate::cards::CardEffect::StartRoundBuildFencesIfStoneHouse { options } => Some(options),
        _ => None,
    }) else {
        return;
    };
    for player in &game.public.players {
        let Some(played_order) = player.played_cards.iter().position(|id| id == "E088") else {
            continue;
        };
        if planned.contains(&player.id) {
            continue;
        }
        let options: Vec<_> = tiers
            .iter()
            .copied()
            .filter(|&(wood, count)| build(player, wood, count).is_some())
            .collect();
        if !options.is_empty() {
            queue.enqueue(RoundBoundaryOffer {
                stage: RoundBoundaryStage::BeforeRoundStart,
                player: player.id,
                card_id: "E088".into(),
                played_order,
                kind: RoundBoundaryOfferKind::FenceMaster { options },
                optional: true,
            });
        }
    }
}

pub(super) fn resolve(
    player: &mut Player,
    round: u8,
    options: &[(u32, u32)],
    resolution: RoundBoundaryResolution,
) -> Result<(), String> {
    if !player.played_cards.iter().any(|id| id == "E088") {
        return Err("stale E088 offer".into());
    }
    let choice = match resolution {
        RoundBoundaryResolution::Decline => RoundStartPlanChoice::Skip,
        RoundBoundaryResolution::BuildFences { wood } => {
            let &(_, count) = options
                .iter()
                .find(|&&(cost, _)| cost == wood)
                .ok_or("invalid E088 tier")?;
            RoundStartPlanChoice::Select(format!("{wood}:{count}"))
        }
        _ => return Err("invalid E088 answer".into()),
    };
    let mut trial = player.clone();
    trial.record_round_start_plan("E088", round, choice);
    if !consume(&mut trial, round, options) {
        return Err("E088 layout no longer legal".into());
    }
    *player = trial;
    Ok(())
}

pub(crate) fn consume(player: &mut Player, round: u8, options: &[(u32, u32)]) -> bool {
    let key = match player.take_round_start_plan("E088", round) {
        Some(RoundStartPlanChoice::Skip) => return true,
        Some(RoundStartPlanChoice::Select(key)) => key,
        _ => return false,
    };
    for &(wood, count) in options {
        if key == format!("{wood}:{count}") {
            if let Some(result) = build(player, wood, count) {
                *player = result;
                return true;
            }
        }
    }
    false
}

fn build(player: &Player, wood: u32, count: u32) -> Option<Player> {
    if player.house != House::Stone || player.supply.wood < wood {
        return None;
    }
    let try_layout = |regions: &[Vec<usize>]| {
        let edges = crate::engine::fence_edges(player, regions)?;
        if edges.difference(&player.fences).count() != count as usize {
            return None;
        }
        // E088 charges a fixed price. Cover the ordinary segment charge only
        // for this trial, without substituting wood for physical fence pieces.
        let mut trial = player.clone();
        trial.supply.wood -= wood;
        trial.free_fence_wood = count;
        trial.palisade_perimeter_fences = false;
        crate::engine::build_pastures_with_plan(&mut trial, regions, None, None).ok()?;
        trial.free_fence_wood = player.free_fence_wood;
        trial.palisade_perimeter_fences = player.palisade_perimeter_fences;
        (trial.fences == edges).then_some(trial)
    };
    // A single adjacent cell can add three edges. Two adjacent empty cells
    // sharing two edges with existing pastures can add four as one region.
    let empty = |&i: &usize| matches!(player.farm[i].tile, Tile::Empty);
    for i in (0..FARM_CELLS).filter(empty) {
        if let Some(result) = try_layout(&[vec![i]]) {
            return Some(result);
        }
        for j in crate::model::neighbors(i)
            .into_iter()
            .filter(empty)
            .filter(|&j| j > i)
        {
            if let Some(result) =
                try_layout(&[vec![i, j]]).or_else(|| try_layout(&[vec![i], vec![j]]))
            {
                return Some(result);
            }
        }
    }
    None
}
