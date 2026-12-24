// C057 — see data/bga-card-base-ledger.csv, row C057.
use crate::cards::*;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C057".into(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayExchangeGain { give: Good::Food, give_amount: 3, receive: Good::Vegetable, receive_amount: 1 },
            CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![
                    AnytimeWindowKind::OwnTurnBeforeWork,
                    AnytimeWindowKind::OwnTurnAfterWork,
                ],
                frequency: AnytimeFrequency::Unlimited,
                commit_boundary: CommitBoundary::ReversibleUntilBarrier,
                triggers_downstream: false,
                action: AnytimeActionKind::FarmExchange(AnytimeExchange::Crudite),
            }),
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

pub(crate) fn stack(p: &Player, site: usize) -> Option<u8> {
    match p.farm.get(site)?.tile {
        Tile::Field { crop: Some(Crop::Vegetable), remaining } if remaining >= 2 => Some(remaining),
        _ => None,
    }
}

pub(crate) fn apply(p: &mut Player, site: usize) -> Result<(), String> {
    let mut count = u32::from(stack(p, site).ok_or("expected stacked vegetables")?);
    crate::anytime_free_action_ops::apply_crudite_field_discard(&mut p.supply, &mut count)?;
    p.farm[site].tile = Tile::Field { crop: Some(Crop::Vegetable), remaining: count as u8 };
    Ok(())
}
