// C050 — see data/bga-card-base-ledger.csv, row C050.
use crate::cards::*;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C050".into(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 1,
        effects: vec![
            CardEffect::Prerequisite { rule: CardRequirement::MinimumStables(3) },
            CardEffect::Prerequisite { rule: CardRequirement::PastureCount(3) },
            CardEffect::OnPlayGainPerRemainingRound { good: Good::Food, amount: 1, bonus_points: 0 },
            CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![
                    AnytimeWindowKind::OwnTurnBeforeWork,
                    AnytimeWindowKind::OwnTurnAfterWork,
                ],
                frequency: AnytimeFrequency::Unlimited,
                commit_boundary: CommitBoundary::ReversibleUntilBarrier,
                triggers_downstream: false,
                action: AnytimeActionKind::FarmExchange(AnytimeExchange::StableYard { receive_animals: vec![Animal::Cattle] }),
            }),
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

use crate::action_timing_ops::{remove_farm_animal_at, FarmAnimalExchangeOption, FarmAnimalExchangeRule};
use crate::engine::AnytimePayload;

// Pay the boar first on a projection. The existing farm exchange then
// removes the selected sheep before testing the chosen cattle destination.
fn trade(receive_animals: &[Animal]) -> FarmAnimalExchangeRule {
    FarmAnimalExchangeRule {
        card_id: "C050".into(),
        give_animal: Animal::Sheep,
        give_amount: 1,
        receive_options: receive_animals.iter().map(|&animal| {
            FarmAnimalExchangeOption::Animal { animal, amount: 1 }
        }).collect(),
    }
}

pub(crate) fn choices(p: &Player, animals: &[Animal], defs: &[CardDefinition]) -> Vec<AnytimePayload> {
    let mut choices = Vec::new();
    for (boar, _) in crate::hints::animal_locations(p, Animal::Boar) {
        let mut projected = p.clone();
        if remove_farm_animal_at(&mut projected, Animal::Boar, Some(&boar)).is_ok() {
            for sheep_trade in trade(animals).legal_choices(&projected, defs) {
                choices.push(AnytimePayload::StableYard { boar: boar.clone(), sheep_trade });
            }
        }
    }
    choices
}

pub(crate) fn apply(p: &mut Player, animals: &[Animal], payload: &AnytimePayload, defs: &[CardDefinition]) -> Result<(), String> {
    let AnytimePayload::StableYard { boar, sheep_trade } = payload else {
        return Err("expected sheep, boar and cattle housing".into());
    };
    let mut next = p.clone();
    remove_farm_animal_at(&mut next, Animal::Boar, Some(boar))?;
    trade(animals).apply_choice(&mut next, sheep_trade, defs)?;
    *p = next;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card_pool::CardReview;
    use crate::registry::CardRegistryBuilder;

    #[test]
    fn animal_only_rewards_are_checked_in_both_validators() {
        for (animals, valid) in [
            (vec![Animal::Cattle], true),
            (vec![], false),
            (vec![Animal::Sheep], false),
            (vec![Animal::Cattle; 31], false),
        ] {
            let mut card = card_definition();
            let Some(CardEffect::Anytime(spec)) = card.effects.last_mut() else { panic!() };
            spec.action = AnytimeActionKind::FarmExchange(AnytimeExchange::StableYard {
                receive_animals: animals,
            });
            let mut set = verified_basic_card_set(2).unwrap();
            set.definitions.push(card.clone());
            assert_eq!(set.validate(2).is_ok(), valid);
            let built = CardRegistryBuilder::new().add_card(
                card.id, card.kind, card.cost, card.points, card.effects,
                card.use_limit, card.post_play, CardReview::unverified("C050"),
            ).and_then(CardRegistryBuilder::freeze);
            assert_eq!(built.is_ok(), valid);
        }
    }
}
