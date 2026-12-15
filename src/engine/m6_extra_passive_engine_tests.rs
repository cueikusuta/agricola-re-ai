use super::*;
use crate::cards::{
    play, verified_extra_simple_cards, verified_multiplayer_passive_cards, CardKind, CardSet,
};
#[test]
fn b010_enables_family_growth_without_physical_room() {
    let set = CardSet {
        definitions: verified_extra_simple_cards(),
    };
    let mut p = Player::new(0, 0);
    p.supply.wood = 3;
    p.supply.food = 3;
    assert!(grow(&mut p.clone(), true, 1).is_err());
    play(
        &set,
        &mut vec!["B010".into()],
        &mut p,
        "B010",
        CardKind::MinorImprovement,
        1,
        0,
    )
    .unwrap();
    grow(&mut p, true, 1).unwrap();
    assert_eq!(p.family, 3);
    assert_eq!(p.rooms(), 2);
}
#[test]
fn a143_discount_on_major_and_renovation() {
    let set = CardSet {
        definitions: verified_multiplayer_passive_cards(3),
    };
    let mut p = Player::new(0, 0);
    play(
        &set,
        &mut vec!["A143".into()],
        &mut p,
        "A143",
        CardKind::Occupation,
        1,
        0,
    )
    .unwrap();
    assert!(major_cost(&p, Improvement::Well).contains(&(Good::Stone, 2)));
    p.house = House::Clay;
    p.supply.reed = 1;
    p.supply.stone = 1;
    assert!(can_renovate(&p));
    renovate(&mut p).unwrap();
    assert_eq!(p.house, House::Stone);
}
