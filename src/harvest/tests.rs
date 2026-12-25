use super::*;

#[test]
fn b021_c105_and_d072_fourth_receipts_notify_growth_before_feeding() {
    for basket in [false, true] {
        for accept in [false, true] {
            let cards = crate::cards::card_set_for_game(2, true);
            let source = if basket { "C105" } else { "D072" };
            assert!(cards.definition(source).is_some());
            let mut game = Game::with_cards(Config::default(), cards).unwrap();
            game.public.round = 4;
            let owner = &mut game.public.players[0];
            owner.played_cards = vec!["B021".into(), "E113".into(), source.into()];
            owner.supply.food = 10;
            let counter = if basket { 1 } else { 2 };
            if !basket {
                owner.farm[2].tile = Tile::Field {
                    crop: Some(Crop::Grain),
                    remaining: 2,
                };
                owner.farm[6].stable = true;
            }
            game.public
                .card_accumulations
                .entry(0)
                .or_default()
                .entry("B021".into())
                .or_default()
                .insert(Good::Food, counter);
            let plans = [
                FeedingPlan {
                    c105_basket_carrier_purchase: basket && accept,
                    d072_extra_harvest_fields: if !basket && accept { vec![2] } else { vec![] },
                    ..FeedingPlan::default()
                },
                FeedingPlan::default(),
            ];
            let breeding: Vec<_> = game
                .public
                .players
                .iter()
                .map(BreedingPlan::simple)
                .collect();
            game.harvest(&plans, &breeding).unwrap();
            let owner = &game.public.players[0];
            assert_eq!(owner.family, 2 + u8::from(accept), "{source}");
            assert_eq!(owner.supply.vegetable, u32::from(accept), "{source}");
            assert_eq!(
                owner.supply.grain,
                u32::from(!basket) + u32::from(accept),
                "{source}"
            );
            let remaining = game
                .public
                .card_accumulations
                .get(&0)
                .and_then(|cards| cards.get("B021"))
                .and_then(|goods| goods.get(&Good::Food))
                .copied()
                .unwrap_or_default();
            assert_eq!(remaining, u32::from(!accept), "{source}");
        }
    }
}
#[test]
fn newborn_costs_one_food_and_is_reset_after_harvest() {
    let mut player = Player::new(0, 3);
    player.family = 3;
    player.newborns = 1;
    feed(&mut player, &FeedingPlan::default()).unwrap();
    assert_eq!(player.begging, 2);
}
#[test]
fn e159_feeding_discount_reduces_food_owed_per_family_member() {
    // E159 老いた守銭奴: each family member needs 1 less food —
    // adults 2→1, newborns 1→0 (printed 「家族1人あたり…1つ減る」).
    // 3 adults + 1 newborn: normal owed = 3*2 + 1 = 7;
    // with E159 owed = 3*1 + 1*0 = 3 (PR #778 scenario).
    let mut player = Player::new(0, 5);
    player.family = 4;
    player.newborns = 1;
    player.played_cards.push("E159".into());
    player.feeding_discount_per_person = 1;
    feed(&mut player, &FeedingPlan::default()).unwrap();
    assert_eq!(player.supply.food, 2, "5 stored - 3 owed");
    assert_eq!(player.begging, 0);

    // Control: the same family without the discount still owes 7.
    let mut plain = Player::new(0, 5);
    plain.family = 4;
    plain.newborns = 1;
    feed(&mut plain, &FeedingPlan::default()).unwrap();
    assert_eq!(plain.supply.food, 0);
    assert_eq!(plain.begging, 2, "7 owed - 5 stored");
}

#[test]
fn e159_feeding_discount_costs_saturate_at_zero() {
    // A discount of 2 floors both the adult cost (2-2) and the newborn
    // cost (1-2) at zero instead of underflowing.
    let mut player = Player::new(0, 0);
    player.family = 3;
    player.newborns = 1;
    player.feeding_discount_per_person = 2;
    feed(&mut player, &FeedingPlan::default()).unwrap();
    assert_eq!(player.begging, 0, "owed = 2*0 + 1*0 = 0");
}

#[test]
fn edible_breeding_pair_must_be_used_to_feed() {
    let mut player = Player::new(0, 0);
    player.improvements.push(Improvement::Hearth4);
    player.pet = Some(Animal::Sheep);
    player.farm[14].stable = true;
    player.farm[14].stable_animal = Some(Animal::Sheep);
    feed(&mut player, &FeedingPlan::default()).unwrap();
    assert_eq!(player.begging, 0);
    assert_eq!(player.animal_count(Animal::Sheep), 0);
}
#[test]
fn priorities_can_preserve_grain_when_food_is_sufficient() {
    let mut original = Player::new(0, 2);
    original.supply.grain = 4;
    original.improvements.push(Improvement::Hearth4);
    original.pet = Some(Animal::Cattle);
    let mut eat_grain = original.clone();
    let mut eat_cattle = original.clone();
    let grain_first = FeedingPlan::default();
    let mut cattle_first = FeedingPlan::default();
    cattle_first.priorities.swap(5, 8);
    cattle_first.preserve_pairs_first = false;
    feed(&mut eat_grain, &grain_first).unwrap();
    feed(&mut eat_cattle, &cattle_first).unwrap();
    assert!(eat_cattle.supply.grain > eat_grain.supply.grain);
}
#[test]
fn plan_rejects_missing_and_repeated_sources() {
    let mut plan = FeedingPlan::default();
    plan.priorities.push(FeedSource::Cattle);
    assert!(plan.validate().is_err());
    plan.priorities.pop();
    plan.priorities.pop();
    assert!(plan.validate().is_err());
}
