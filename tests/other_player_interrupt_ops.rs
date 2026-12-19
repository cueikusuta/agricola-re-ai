use agricola_re_ai::model::{Good, Supply};
use agricola_re_ai::other_player_interrupt_ops::{
    apply_cordmaker_interrupt, apply_puppeteer_interrupt, apply_resource_recycler_interrupt,
    apply_riparian_builder_interrupt, evaluate_stagehand_interrupt, riparian_builder_room_cost,
    CordmakerChoice, InterruptError, PuppeteerOutcome, RoomBuildMaterial, StagehandAction,
};

#[test]
fn a128_riparian_builder_discounts_clay_and_stone_rooms_for_other_player_only() {
    assert_eq!(
        riparian_builder_room_cost(RoomBuildMaterial::Clay),
        vec![(Good::Clay, 4), (Good::Reed, 2)]
    );
    assert_eq!(
        riparian_builder_room_cost(RoomBuildMaterial::Stone),
        vec![(Good::Stone, 3), (Good::Reed, 2)]
    );

    let mut owner = Supply::default();
    owner.set(Good::Stone, 3);
    owner.set(Good::Reed, 2);

    assert_eq!(
        apply_riparian_builder_interrupt(&mut owner, 0, 0, RoomBuildMaterial::Stone),
        Err(InterruptError::SelfActionNotAllowed)
    );

    apply_riparian_builder_interrupt(&mut owner, 1, 0, RoomBuildMaterial::Stone)
        .expect("stone room built with 2 stone discount");
    assert_eq!(owner.get(Good::Stone), 0);
    assert_eq!(owner.get(Good::Reed), 0);
}

#[test]
fn a142_cordmaker_triggers_on_two_or_more_reed_with_two_choices() {
    let mut owner = Supply::default();
    assert_eq!(
        apply_cordmaker_interrupt(&mut owner, 1, CordmakerChoice::GainGrain),
        Err(InterruptError::ConditionNotMet)
    );

    apply_cordmaker_interrupt(&mut owner, 2, CordmakerChoice::GainGrain).expect("gain 1 grain");
    assert_eq!(owner.get(Good::Grain), 1);

    assert_eq!(
        apply_cordmaker_interrupt(&mut owner, 3, CordmakerChoice::BuyVegetable),
        Err(InterruptError::InsufficientResource {
            good: Good::Food,
            required: 2,
            available: 0,
        })
    );

    owner.set(Good::Food, 2);
    apply_cordmaker_interrupt(&mut owner, 2, CordmakerChoice::BuyVegetable).expect("buy 1 veg");
    assert_eq!(owner.get(Good::Food), 0);
    assert_eq!(owner.get(Good::Vegetable), 1);
}

#[test]
fn a150_stagehand_grants_sub_action_only_when_other_player_uses_farmland() {
    assert_eq!(
        evaluate_stagehand_interrupt(2, 2, StagehandAction::Fencing),
        Err(InterruptError::SelfActionNotAllowed)
    );
    assert_eq!(
        evaluate_stagehand_interrupt(1, 2, StagehandAction::Cultivation),
        Ok(StagehandAction::Cultivation)
    );
    assert_eq!(
        evaluate_stagehand_interrupt(1, 2, StagehandAction::BuildStables),
        Ok(StagehandAction::BuildStables)
    );
}

#[test]
fn c149_resource_recycler_requires_clay_house_and_pays_two_food() {
    let mut owner = Supply::default();
    owner.set(Good::Food, 2);

    assert_eq!(
        apply_resource_recycler_interrupt(&mut owner, 1, 1, RoomBuildMaterial::Clay),
        Err(InterruptError::SelfActionNotAllowed)
    );
    assert_eq!(
        apply_resource_recycler_interrupt(&mut owner, 0, 1, RoomBuildMaterial::Wood),
        Err(InterruptError::ConditionNotMet)
    );
    assert_eq!(owner.get(Good::Food), 2);

    apply_resource_recycler_interrupt(&mut owner, 0, 1, RoomBuildMaterial::Clay)
        .expect("build clay room for 2 food");
    assert_eq!(owner.get(Good::Food), 0);
}

#[test]
fn c152_puppeteer_transfers_one_food_to_actor_for_free_occupation() {
    let mut owner = Supply::default();
    let mut actor = Supply::default();
    actor.set(Good::Food, 2);

    assert_eq!(
        apply_puppeteer_interrupt(&mut owner, &mut actor, 1, 0),
        Err(InterruptError::InsufficientResource {
            good: Good::Food,
            required: 1,
            available: 0,
        })
    );
    assert_eq!(actor.get(Good::Food), 2);

    owner.set(Good::Food, 3);
    let out = apply_puppeteer_interrupt(&mut owner, &mut actor, 1, 0).expect("puppeteer ok");
    assert_eq!(
        out,
        PuppeteerOutcome {
            food_transferred_to_actor: 1,
            free_occupation_play_granted: true,
        }
    );
    assert_eq!(owner.get(Good::Food), 2);
    assert_eq!(actor.get(Good::Food), 3);
}
