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

use crate::engine::AnytimePayload;
use crate::card_field::{CardFieldRemovalCause, remove_from_card_field};

pub(crate) fn choices(p: &Player) -> Vec<AnytimePayload> {
    let mut out: Vec<_> = (0..p.farm.len())
        .filter(|&site| stack(p, site).is_some())
        .map(|site| AnytimePayload::FarmCells(vec![site]))
        .collect();
    for field in &p.card_fields {
        for (slot, planting) in field.slots.iter().enumerate() {
            if planting.as_ref().is_some_and(|s| {
                s.crop.as_crop() == Some(Crop::Vegetable) && s.remaining >= 2
            }) {
                out.push(AnytimePayload::CardField { card_id: field.spec.card_id.clone(), slot });
            }
        }
    }
    out
}

pub(crate) fn discard(p: &mut Player, payload: &AnytimePayload) -> Result<(), String> {
    match payload {
        AnytimePayload::FarmCells(cells) if cells.len() == 1 => apply(p, cells[0]),
        AnytimePayload::CardField { card_id, slot } if choices(p).contains(payload) => {
            remove_from_card_field(p, card_id, *slot, 1, CardFieldRemovalCause::CardEffect)?;
            p.supply.gain(Good::Food, 4);
            Ok(())
        }
        _ => Err("expected stacked vegetables".into()),
    }
}
