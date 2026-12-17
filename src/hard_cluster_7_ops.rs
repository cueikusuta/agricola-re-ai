//! Priority 4 Hard Cluster 7 card mechanics
//! (A060, C162, C168, D053, D059, D074, D129, D159).
//! These cards remain `effects: null` in `data/bga-card-specs/*.json` due to engine/vocab
//! blockers and are intentionally kept unregistered in `band_*.rs` while providing
//! verified helper logic and unit tests.

use crate::model::{Animal, Good, Player};

/// A060 Oriental Fireplace / D059 Earth Oven upgrade eligibility.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReturnedOvenKind {
    Fireplace,
    CookingHearth,
}

pub fn a060_can_return_improvement(kind: ReturnedOvenKind) -> bool {
    matches!(
        kind,
        ReturnedOvenKind::Fireplace | ReturnedOvenKind::CookingHearth
    )
}

pub fn d059_can_return_improvement(kind: ReturnedOvenKind) -> bool {
    matches!(kind, ReturnedOvenKind::Fireplace)
}

/// C162 Forest Owner (森の所有者):
/// Public action space: non-owner user gains 3 wood and owner gains 1 wood;
/// owner user gains 4 wood.
pub fn c162_use_action_space(
    owner: &mut Player,
    user_is_owner: bool,
    other_user: Option<&mut Player>,
) -> bool {
    if user_is_owner {
        owner
            .supply
            .set(Good::Wood, owner.supply.get(Good::Wood) + 4);
        true
    } else if let Some(user) = other_user {
        user.supply.set(Good::Wood, user.supply.get(Good::Wood) + 3);
        owner
            .supply
            .set(Good::Wood, owner.supply.get(Good::Wood) + 1);
        true
    } else {
        false
    }
}

/// C168 Animal Catcher (動物捕獲人):
/// When using Day Laborer, instead of 2 food may take 1 of each animal type (Sheep, Boar, Cattle)
/// and incur a 1-food obligation per remaining harvest.
pub fn c168_day_laborer_animals(remaining_harvests: u32) -> ([Animal; 3], u32) {
    (
        [Animal::Sheep, Animal::Boar, Animal::Cattle],
        remaining_harvests,
    )
}

/// D053 Tea House (喫茶店):
/// Once per round, may skip the turn placing the 2nd person to gain 1 food;
/// the skipped person remains unplaced for a later turn in the same round.
pub fn d053_skip_second_person_turn(
    player: &mut Player,
    is_second_person_turn: bool,
    used_this_round: bool,
) -> bool {
    if !is_second_person_turn || used_this_round {
        return false;
    }
    player
        .supply
        .set(Good::Food, player.supply.get(Good::Food) + 1);
    true
}

/// D074 Royal Wood (王室の木材):
/// At end of own turn after using `farm_expansion` or building a major/minor improvement,
/// refund floor(paid_wood / 2) wood (full wood cost must be paid first).
pub fn d074_refund_wood(player: &mut Player, paid_wood: u32) -> u32 {
    let refund = paid_wood / 2;
    if refund > 0 {
        player
            .supply
            .set(Good::Wood, player.supply.get(Good::Wood) + refund);
    }
    refund
}

/// D129 Lumber Virtuoso (木材の達人):
/// Once per harvest, when stock has >= 5 wood, may discard wood down to exactly 5
/// (discarding 0 if stock == 5) to take EITHER Build Stables OR Build Wood Rooms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum D129ActionChoice {
    BuildStables,
    BuildWoodRooms,
}

pub fn d129_discard_down_to_five(
    player: &mut Player,
    used_this_harvest: bool,
    _choice: D129ActionChoice,
) -> bool {
    if used_this_harvest {
        return false;
    }
    let wood = player.supply.get(Good::Wood);
    if wood < 5 {
        return false;
    }
    let discard = wood - 5;
    if discard > 0 {
        let _ = player.supply.pay(Good::Wood, discard);
    }
    true
}

/// D159 Reed Seller (葦売り / Reed Gourd Merchant):
/// Anytime: owner may convert 1 reed -> 3 food, unless another player intercepts by paying
/// 2 food to the owner to buy that 1 reed instead (owner chooses among interceptors).
pub fn d159_convert_or_sell_reed(owner: &mut Player, buyer: Option<&mut Player>) -> bool {
    if owner.supply.pay(Good::Reed, 1).is_err() {
        return false;
    }
    if let Some(other) = buyer {
        if other.supply.pay(Good::Food, 2).is_ok() {
            owner
                .supply
                .set(Good::Food, owner.supply.get(Good::Food) + 2);
            other
                .supply
                .set(Good::Reed, other.supply.get(Good::Reed) + 1);
            return true;
        }
    }
    owner
        .supply
        .set(Good::Food, owner.supply.get(Good::Food) + 3);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a060_and_d059_oven_return_rules() {
        assert!(a060_can_return_improvement(ReturnedOvenKind::Fireplace));
        assert!(a060_can_return_improvement(ReturnedOvenKind::CookingHearth));
        assert!(d059_can_return_improvement(ReturnedOvenKind::Fireplace));
        assert!(!d059_can_return_improvement(
            ReturnedOvenKind::CookingHearth
        ));
    }

    #[test]
    fn c162_forest_owner_wood_payouts() {
        let mut owner = Player::new(0, 0);
        let mut other = Player::new(1, 0);
        assert!(c162_use_action_space(&mut owner, false, Some(&mut other)));
        assert_eq!(other.supply.get(Good::Wood), 3);
        assert_eq!(owner.supply.get(Good::Wood), 1);
        assert!(c162_use_action_space(&mut owner, true, None));
        assert_eq!(owner.supply.get(Good::Wood), 5);
    }

    #[test]
    fn c168_and_d053_and_d074_mechanics() {
        let (animals, obligation) = c168_day_laborer_animals(4);
        assert_eq!(animals, [Animal::Sheep, Animal::Boar, Animal::Cattle]);
        assert_eq!(obligation, 4);

        let mut p = Player::new(0, 0);
        assert!(!d053_skip_second_person_turn(&mut p, false, false));
        assert!(d053_skip_second_person_turn(&mut p, true, false));
        assert_eq!(p.supply.get(Good::Food), 1);
        assert!(!d053_skip_second_person_turn(&mut p, true, true));

        assert_eq!(d074_refund_wood(&mut p, 5), 2);
        assert_eq!(p.supply.get(Good::Wood), 2);
    }

    #[test]
    fn d129_lumber_virtuoso_discard_down_to_five() {
        let mut p = Player::new(0, 0);
        p.supply.set(Good::Wood, 4);
        assert!(!d129_discard_down_to_five(
            &mut p,
            false,
            D129ActionChoice::BuildStables
        ));
        p.supply.set(Good::Wood, 5);
        assert!(d129_discard_down_to_five(
            &mut p,
            false,
            D129ActionChoice::BuildStables
        ));
        assert_eq!(p.supply.get(Good::Wood), 5);
        p.supply.set(Good::Wood, 8);
        assert!(d129_discard_down_to_five(
            &mut p,
            false,
            D129ActionChoice::BuildWoodRooms
        ));
        assert_eq!(p.supply.get(Good::Wood), 5);
    }

    #[test]
    fn d159_reed_seller_convert_and_intercept() {
        let mut owner = Player::new(0, 0);
        let mut buyer = Player::new(1, 0);
        owner.supply.set(Good::Reed, 2);
        buyer.supply.set(Good::Food, 2);

        assert!(d159_convert_or_sell_reed(&mut owner, Some(&mut buyer)));
        assert_eq!(owner.supply.get(Good::Food), 2);
        assert_eq!(buyer.supply.get(Good::Food), 0);
        assert_eq!(buyer.supply.get(Good::Reed), 1);

        assert!(d159_convert_or_sell_reed(&mut owner, None));
        assert_eq!(owner.supply.get(Good::Food), 5);
        assert_eq!(owner.supply.get(Good::Reed), 0);
    }
}
