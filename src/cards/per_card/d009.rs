// D009 獲物の交換 (Game Trade) - per-card definition (Issue #2798).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, ExchangeResource, PostPlayDestination,
};
use crate::model::Animal;

/// Returns the CardDefinition for D009 獲物の交換 (Game Trade).
///
/// Minor improvement, no goods cost, 0 printed points. Printed text (ledger
/// `card_text`, the authoritative source): すぐに猪1と牛1を得る。（すなわち、
/// 羊2を猪1と牛1に交換する。）このカードを出したあと、自分の前に置かず左どなりの
/// プレイヤーの手札に入れる。 On play the owner exchanges 2 sheep for 1 boar +
/// 1 cattle, then the card passes to the left neighbour's hand instead of the
/// played area.
///
/// The printed 羊2 price is an animal cost, which the goods `cost` field
/// cannot express, so it rides the existing exchange vocabulary: the
/// `Prerequisite(MinimumAnimals)` guard rejects a play without the flock and
/// the `OnPlayExchange` give list `[Sheep, Sheep]` prices one exchange unit
/// at 2 sheep. Spec: data/bga-card-specs/D009.json; dispatcher contract
/// tests: tests/ch06_onplay_exchange.rs (D009-normal / D009-no-sheep).
///
/// Registered through the build.rs per-card collector and consumed by
/// `verified_exchange_cards` (the same test-only pool A036 uses); like A036
/// the card stays out of the default registry and the two-player preset.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D009".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumAnimals {
                    animal: Animal::Sheep,
                    number: 2,
                },
            },
            CardEffect::OnPlayExchange {
                give: vec![
                    ExchangeResource::Animal(Animal::Sheep),
                    ExchangeResource::Animal(Animal::Sheep),
                ],
                receive: vec![
                    ExchangeResource::Animal(Animal::Boar),
                    ExchangeResource::Animal(Animal::Cattle),
                ],
                give_is_cost: false,
                optional: false,
                cap: None,
            },
        ],
        post_play: PostPlayDestination::LeftNeighborHand,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, play, verified_band_a_cards, verified_basic_card_set, CardSet,
    };
    use crate::model::{Animal, Pasture, Player};

    fn play_card(id: &str, player: &mut Player) -> Result<(), String> {
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let mut hand = vec![id.to_string()];
        let kind = set.definition(id).unwrap().kind;
        play(&set, &mut hand, player, id, kind, 0, 0)
    }

    /// 2 sheep in a real pasture; two empty stables receive the boar and the
    /// cattle. Animals are placed through the canonical placement vocabulary
    /// (auto_animal_plan + engine::place_animals), never by manufacturing a
    /// cell-less pasture (Round 1 review P2).
    fn player_with_two_sheep() -> Player {
        let mut player = Player::new(0, 0);
        player.pastures.push(Pasture {
            id: 1,
            cells: vec![0, 1],
            animal: Some(Animal::Sheep),
            quantity: 2,
        });
        player.farm[2].stable = true;
        player.farm[3].stable = true;
        assert_eq!(player.animal_count(Animal::Sheep), 2);
        player
    }

    // Legacy `cards::play` projection: one exchange unit, so 2 sheep are
    // paid and 1 boar + 1 cattle arrive. The left-neighbour pass of the
    // printed text is exercised on the production dispatcher path by
    // tests/ch06_onplay_exchange.rs (D009 lands in seat 1's hand).
    #[test]
    fn d009_exchanges_sheep_for_boar_and_cattle() {
        let mut player = player_with_two_sheep();
        play_card("D009", &mut player).unwrap();
        // Prerequisite: 2 sheep (consumed by the exchange, one 2-sheep price)
        assert_eq!(player.animal_count(Animal::Sheep), 0);
        // Receive: 1 boar + 1 cattle
        assert_eq!(player.animal_count(Animal::Boar), 1);
        assert_eq!(player.animal_count(Animal::Cattle), 1);
        assert_eq!(player.played_cards, vec!["D009"]);
    }

    #[test]
    fn d009_cannot_play_without_sheep() {
        let mut player = Player::new(0, 0);
        let old = player.clone();
        assert!(play_card("D009", &mut player).is_err());
        assert_eq!(player, old);
    }

    // Issue #2798 completion condition: the definition is auto-collected by
    // build.rs and registered exactly once.
    #[test]
    fn d009_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == "D009")
                .count(),
            1
        );
    }

    // The band-A per-card chain excludes D009 by exact id, so the D-deck
    // definition must not leak into the band-A pool (and from there into the
    // default registry deal pool).
    #[test]
    fn d009_stays_out_of_the_band_a_pool() {
        assert!(verified_band_a_cards().iter().all(|card| card.id != "D009"));
    }

    // Task constraint carried over from the verified_exchange_cards pool: the
    // exchange cards stay OUT of `verified_basic_card_set` (the 2-player
    // preset), so the preset card count and the MCTS content-hash digest are
    // unchanged.
    #[test]
    fn d009_is_absent_from_the_two_player_preset() {
        let preset = verified_basic_card_set(2).unwrap();
        assert!(preset.definition("D009").is_none());
        assert!(verified_basic_card_set(3).is_err());
    }
}
