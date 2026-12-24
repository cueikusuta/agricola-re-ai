// C101 — see data/bga-card-base-ledger.csv, row C101.
use crate::cards::*;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C101".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![
                    AnytimeWindowKind::OwnTurnBeforeWork,
                    AnytimeWindowKind::OwnTurnAfterWork,
                ],
                frequency: AnytimeFrequency::OncePerRound,
                commit_boundary: CommitBoundary::ReversibleUntilBarrier,
                triggers_downstream: false,
                action: AnytimeActionKind::FarmExchange(AnytimeExchange::StallHolder),
            }),
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

pub(crate) fn apply(p: &mut Player) -> Result<(), String> {
    let stables = crate::field_crop_batch3_ops::count_unfenced_stables(&p.farm);
    let trade = crate::anytime_free_action_ops::apply_stall_holder_trade(
        &mut p.supply, stables as u32, false,
    ).map_err(|e| format!("stall holder: {e:?}"))?;
    p.bonus_points = p.bonus_points.checked_add(trade.bonus_points as i32).ok_or("point overflow")?;
    Ok(())
}
