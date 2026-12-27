//! D095's one purchase. Its four temporary substitutions never enter player
//! state, affect another purchase, or alter ordinary improvement pricing.
use super::*;
use crate::model::{CostSubstitutionPlan, CostSubstitutionRule, CostSubstitutionScope};
use crate::pending::SiteManagerOption;

fn payment_projection(player: &Player) -> Player {
    let mut payer = player.clone();
    payer
        .cost_substitutions
        .extend(
            [Good::Wood, Good::Clay, Good::Reed, Good::Stone].map(|material_from| {
                CostSubstitutionRule {
                    scope: CostSubstitutionScope::ImprovementCost,
                    material_from,
                    material_to: Good::Food,
                    max_per_action: Some(1),
                }
            }),
        );
    payer
}

impl Game {
    pub(crate) fn site_manager_options(&self, player_id: usize) -> Result<Vec<SiteManagerOption>> {
        let player = &self.public.players[player_id];
        let credited =
            crate::cards::payer_before_improvement_cost(&self.card_set.definitions, player)?;
        let payer = payment_projection(&credited);
        let mut options = Vec::new();
        for &improvement in &self.public.improvement_market {
            let base =
                major_cost_with_cards(&self.card_set.definitions, &payer, improvement, false)?
                    .into_iter()
                    .collect();
            for plan in payer
                .enumerate_cost_substitution_plans(CostSubstitutionScope::ImprovementCost, &base)
            {
                let mut cost = payer.resolve_cost_with_substitution_plan(
                    CostSubstitutionScope::ImprovementCost,
                    &base,
                    Some(&plan),
                )?;
                cost.retain(|_, amount| *amount > 0);
                options.push(SiteManagerOption {
                    improvement,
                    mode: PurchaseMode::Pay,
                    plan,
                    cost,
                });
            }
            for fireplace in [Improvement::Fireplace2, Improvement::Fireplace3] {
                if matches!(improvement, Improvement::Hearth4 | Improvement::Hearth5)
                    && player.improvements.contains(&fireplace)
                {
                    options.push(SiteManagerOption {
                        improvement,
                        mode: PurchaseMode::Exchange(fireplace),
                        plan: CostSubstitutionPlan::default(),
                        cost: BTreeMap::new(),
                    });
                }
            }
        }
        Ok(options)
    }

    pub(crate) fn resolve_site_manager_purchase(
        &mut self,
        player_id: usize,
        offered: &[SiteManagerOption],
        option_index: usize,
        baking: &[BakeAllocation],
    ) -> Result<()> {
        let option = offered
            .get(option_index)
            .ok_or("invalid Site Manager option")?;
        if !self.public.players[player_id]
            .played_cards
            .iter()
            .any(|id| id == "D095")
            || !self.site_manager_options(player_id)?.contains(option)
        {
            return Err("Site Manager option is no longer payable".into());
        }
        let mut payer = payment_projection(&self.public.players[player_id]);
        let actual_rules = self.public.players[player_id].cost_substitutions.len();
        buy_improvement(
            &mut payer,
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            &mut self.public.well_food_schedule,
            self.public.round,
            option.improvement,
            PurchaseArgs {
                instant_bake: 0,
                allocation: Some(baking),
                mode: option.mode,
                substitution_plan: Some(&option.plan),
                card_defs: &self.card_set.definitions,
                via_minor: false,
            },
        )?;
        payer.cost_substitutions.truncate(actual_rules);
        self.public.players[player_id] = payer;
        // D095's discounted purchase is a "build" event like any other: E144
        // Wares Salesman fires when the built improvement converts a building
        // resource to food (Joinery/Pottery/Basketry).
        crate::card_events::trigger_wares_salesman_for_building_resources(
            &mut self.public.players,
            &self.card_set,
            crate::card_events::building_resources_converted_to_food_by_improvement(
                option.improvement,
            ),
            None,
        );
        // E156 粘土坑所有者: a discounted (Site Manager) build is a
        // 「建設」 for other players' Claypit Owner (printed cost).
        crate::card_events::trigger_claypit_owner_improvement(
            player_id,
            &mut self.public.players,
            &option.improvement.cost(),
        )?;
        // C137 炭焼き: a baking major build is a 「建設」 event for every
        // seat holding the card; the builder's own seat fires too.
        crate::card_events::trigger_charcoal_burner_for_major(
            &mut self.public.players,
            option.improvement,
        )?;
        Ok(())
    }
}
