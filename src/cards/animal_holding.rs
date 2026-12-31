//! カード上・特殊場所での家畜収容カード (common card-holding infrastructure,
//! `crate::card_animal_hold`) のカード定義とテスト.
use super::{CardDefinition, CardEffect, CardKind, CardRequirement, PassiveRule};
use crate::model::{Animal, Crop, Good};

/// The 18 implemented animal-holding cards (stable CardId assignments and
/// validated definitions; the pasture/stable/breeding rule modifiers B115,
/// D011, E012, E084 ride the PassiveRule vocabulary, the rest ride the AnimalHolding
/// capacity) implemented on the common infrastructure in
/// [`crate::card_animal_hold`].
///
/// Capacity sources are dynamic (pasture count, completed feeding phases,
/// occupations in front, grain in supply, room count, wood on the card), so a
/// shrinking space returns its surplus animals to the general supply — the
/// engine enforces that at every transaction boundary. A086 調教師 IS in this
/// set; its on-play wood-or-grain choice is resolved as the deterministic
/// default (first option = wood) because a play-time player interrupt cannot
/// be represented by the work executor yet. C089 厩の親方 is deliberately NOT
/// in this set: its "exactly one chosen unfenced stable holds 3 of one
/// species" needs a per-cell chosen-stable enhancement and its on-play
/// "build 1 stable for 1 wood" an optional player decision, so it stays
/// unimplemented until that decision path exists.
pub fn verified_animal_holding_cards() -> Vec<CardDefinition> {
    use crate::card_animal_hold::{SlotCapacity, SlotKind};
    let holding = |id: &str,
                   kind: CardKind,
                   cost: Vec<(Good, u32)>,
                   points: i32,
                   kind_slot: SlotKind,
                   capacity: SlotCapacity| CardDefinition {
        use_limit: None,
        id: id.to_owned(),
        kind,
        cost,
        points,
        post_play: crate::cards::PostPlayDestination::PlayedArea,
        effects: vec![CardEffect::AnimalHolding {
            kind: kind_slot,
            capacity,
            unused_food_yield: false,
        }],
    };
    vec![
        // A011 ぬかるんだ畑 (Mud Patch): 1 boar on play; each unplanted field
        // tile holds 1 boar.
        CardDefinition {
            use_limit: None,
            id: "A011".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            effects: vec![
                CardEffect::OnPlayGainAnimal {
                    animal: Animal::Boar,
                    amount: 1,
                },
                CardEffect::AnimalHolding {
                    kind: SlotKind::Specific(Animal::Boar),
                    capacity: SlotCapacity::PerUnplantedField,
                    unused_food_yield: false,
                },
            ],
        },
        // A086 調教師 (Animal Tamer): 1 wood or 1 grain on play; 1 animal in each room.
        CardDefinition {
            use_limit: None,
            id: "A086".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            effects: vec![
                CardEffect::OnPlayGainChoice {
                    options: vec![(Good::Wood, 1), (Good::Grain, 1)],
                },
                CardEffect::AnimalHolding {
                    kind: SlotKind::Mixed,
                    capacity: SlotCapacity::PerRoom,
                    unused_food_yield: false,
                },
            ],
        },
        // A148 綿羊飼い (Woolgrower): sheep up to the number of completed
        // feeding phases.
        holding(
            "A148",
            CardKind::Occupation,
            vec![],
            0,
            SlotKind::Specific(crate::model::Animal::Sheep),
            SlotCapacity::PerFeedingPhase,
        ),
        // B011 畝 (Feedyard): 1 animal per pasture, mixed; after each breeding
        // phase 1 food per unused spot.
        CardDefinition {
            use_limit: None,
            id: "B011".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Clay, 1), (Good::Grain, 1)],
            points: 1,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            effects: vec![CardEffect::AnimalHolding {
                kind: SlotKind::Mixed,
                capacity: SlotCapacity::PerPasture,
                unused_food_yield: true,
            }],
        },
        // B012 家畜収容所 (Stockyard): up to 3 animals of one type; not a pasture.
        holding(
            "B012",
            CardKind::MinorImprovement,
            vec![(Good::Wood, 1), (Good::Stone, 1)],
            1,
            SlotKind::SameSpecies,
            SlotCapacity::Fixed(3),
        ),
        // B086 トリュフ探し (Truffle Searcher): boars up to the number of
        // completed feeding phases.
        holding(
            "B086",
            CardKind::Occupation,
            vec![],
            0,
            SlotKind::Specific(crate::model::Animal::Boar),
            SlotCapacity::PerFeedingPhase,
        ),
        // B115 板金工の親方 (Tinsmith Master): +1 animal per pasture without a
        // stable; each sown field takes 1 extra matching crop.
        CardDefinition {
            use_limit: None,
            id: "B115".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            effects: vec![
                CardEffect::Passive {
                    rule: PassiveRule::PastureWithoutStableBonus(1),
                },
                CardEffect::Passive {
                    rule: PassiveRule::ExtraSowCropPerField(1),
                },
            ],
        },
        // B148 ペット仲買人 (Pet Broker): 1 sheep on play; 1 sheep per
        // occupation in front of the owner.
        CardDefinition {
            use_limit: None,
            id: "B148".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            effects: vec![
                CardEffect::OnPlayGainAnimal {
                    animal: Animal::Sheep,
                    amount: 1,
                },
                CardEffect::AnimalHolding {
                    kind: SlotKind::Specific(Animal::Sheep),
                    capacity: SlotCapacity::PerOccupation,
                    unused_food_yield: false,
                },
            ],
        },
        // C011 動物園 (Wildlife Reserve): prerequisite 2 occupations; up to
        // 1 sheep, 1 boar and 1 cattle on the card.
        CardDefinition {
            use_limit: None,
            id: "C011".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 2)],
            points: 1,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::AnimalHolding {
                    kind: SlotKind::Mixed,
                    capacity: SlotCapacity::OnePerSpecies,
                    unused_food_yield: false,
                },
            ],
        },
        // C012 Cattle Farm: 1 cattle per pasture on the farm.
        holding(
            "C012",
            CardKind::MinorImprovement,
            vec![(Good::Wood, 1)],
            0,
            SlotKind::Specific(crate::model::Animal::Cattle),
            SlotCapacity::PerPasture,
        ),
        // C086 家畜の餌係 (Livestock Feeder): 1 grain on play; 1 animal of any
        // type per grain in supply (counts as accommodated on the farm).
        CardDefinition {
            use_limit: None,
            id: "C086".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            effects: vec![
                CardEffect::OnPlayGain {
                    good: Good::Grain,
                    amount: 1,
                },
                CardEffect::AnimalHolding {
                    kind: SlotKind::Mixed,
                    capacity: SlotCapacity::PerGrainInSupply,
                    unused_food_yield: false,
                },
            ],
        },
        // D011 芝生用肥料 (Lawn Fertilizer): 1-space pastures hold 3 animals,
        // 6 with a stable.
        CardDefinition {
            use_limit: None,
            id: "D011".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            effects: vec![CardEffect::Passive {
                rule: PassiveRule::LawnFertilizerSizeOne,
            }],
        },
        // D086 羊仲介者 (Sheep Agent): 1 sheep on each occupation in front of
        // the owner (including this one) that cannot already hold animals.
        holding(
            "D086",
            CardKind::Occupation,
            vec![],
            0,
            SlotKind::Specific(crate::model::Animal::Sheep),
            SlotCapacity::PerOccupationWithoutHolding,
        ),
        // D148 屋内飼育の専門家 (Domestician Expert): 2 sheep per fence space
        // between two orthogonally adjacent rooms.
        holding(
            "D148",
            CardKind::Occupation,
            vec![],
            0,
            SlotKind::Specific(crate::model::Animal::Sheep),
            SlotCapacity::TwoSheepPerRoomGap,
        ),
        // E011 ふれあい動物園 (Petting Zoo): animals of any type up to the
        // room count, while a pasture is adjacent to the house.
        holding(
            "E011",
            CardKind::MinorImprovement,
            vec![(Good::Wood, 1)],
            0,
            SlotKind::Mixed,
            SlotCapacity::PerRoomWithAdjacentPasture,
        ),
        // E012 家畜の寝床 (Animal Bedding): +1 animal per unfenced stable and
        // +2 animals per pasture with a stable. Requires 1 grain field.
        CardDefinition {
            use_limit: None,
            id: "E012".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 1,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumCropFields {
                        crop: Crop::Grain,
                        number: 1,
                    },
                },
                CardEffect::Passive {
                    rule: PassiveRule::UnfencedStableBonus(1),
                },
                CardEffect::Passive {
                    rule: PassiveRule::PastureWithStableBonus(2),
                },
            ],
        },
        // E084 ドリーの母 (Dolly's Mother): sheep breed from 1 animal; the card
        // holds 1 sheep and is worth 1 printed point.
        CardDefinition {
            use_limit: None,
            id: "E084".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 1,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            effects: vec![
                CardEffect::Passive {
                    rule: PassiveRule::SheepBreedingRequirement(1),
                },
                CardEffect::AnimalHolding {
                    kind: SlotKind::Specific(crate::model::Animal::Sheep),
                    capacity: SlotCapacity::Fixed(1),
                    unused_food_yield: false,
                },
            ],
        },
        // E086 檻作り (Pen Builder): wood placed on the card doubles as
        // capacity for animals of any type.
        holding(
            "E086",
            CardKind::Occupation,
            vec![],
            0,
            SlotKind::Mixed,
            SlotCapacity::TwoPerWoodOnCard,
        ),
    ]
}
#[cfg(test)]
mod animal_holding_card_tests {
    use super::*;
    use crate::card_animal_hold::{self, SlotCapacity, SlotKind};
    use crate::cards::{play, CardSet};
    use crate::model::{Player, Tile};
    fn set() -> CardSet {
        CardSet {
            definitions: verified_animal_holding_cards(),
        }
    }
    fn play_card(id: &str, player: &mut Player) -> Result<(), String> {
        let cards = set();
        let mut hand = vec![id.to_string()];
        let kind = cards.definition(id).expect("card in set").kind;
        play(&cards, &mut hand, player, id, kind, 0, 0)
    }
    #[test]
    fn a011_grants_one_boar_on_the_cards_own_space() {
        let mut player = Player::new(0, 0);
        player.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        play_card("A011", &mut player).unwrap();
        assert_eq!(player.animal_count(Animal::Boar), 1);
        assert!(card_animal_hold::holding(&player, "A011").is_some());
        // No free space at all: the animal cannot be accommodated, so it is
        // not gained.
        let mut full = Player::new(0, 0);
        full.pet = Some(Animal::Boar);
        play_card("A011", &mut full).unwrap();
        assert_eq!(full.animal_count(Animal::Boar), 1);
    }
    #[test]
    fn b012_registers_a_same_species_space_of_three() {
        let mut player = Player::new(0, 0);
        player.supply.wood = 1;
        player.supply.stone = 1;
        play_card("B012", &mut player).unwrap();
        assert_eq!(player.card_points, 1);
        let holding = card_animal_hold::holding(&player, "B012").expect("holding");
        assert_eq!(holding.kind, SlotKind::SameSpecies);
        assert_eq!(holding.capacity, SlotCapacity::Fixed(3));
    }
    #[test]
    fn b115_raises_stable_less_pastures_and_sowing() {
        let mut player = Player::new(0, 0);
        play_card("B115", &mut player).unwrap();
        assert_eq!(player.pasture_without_stable_bonus, 1);
        assert_eq!(player.extra_sow_crop_per_field, 1);
        // A 1-space pasture without a stable holds 2 + 1 = 3 animals.
        player.pastures.push(crate::model::Pasture {
            id: 0,
            cells: vec![2],
            animal: Some(Animal::Sheep),
            quantity: 3,
        });
        player.farm[2].tile = Tile::Pasture { id: 0 };
        assert_eq!(player.pasture_capacity(&player.pastures[0]), 3);
    }
    #[test]
    fn d011_makes_one_space_pastures_hold_three_or_six() {
        let mut player = Player::new(0, 0);
        play_card("D011", &mut player).unwrap();
        assert!(player.lawn_fertilizer_size_one);
        player.pastures.push(crate::model::Pasture {
            id: 0,
            cells: vec![2],
            animal: Some(Animal::Sheep),
            quantity: 3,
        });
        player.farm[2].tile = Tile::Pasture { id: 0 };
        assert_eq!(player.pasture_capacity(&player.pastures[0]), 3);
        player.farm[2].stable = true;
        assert_eq!(player.pasture_capacity(&player.pastures[0]), 6);
        // A two-space pasture keeps the base 2-per-space rule.
        player.pastures.push(crate::model::Pasture {
            id: 1,
            cells: vec![3, 4],
            animal: Some(Animal::Boar),
            quantity: 4,
        });
        assert_eq!(player.pasture_capacity(&player.pastures[1]), 4);
    }
    #[test]
    fn e012_bonuses_stables_and_pastures_with_stables() {
        let mut player = Player::new(0, 0);
        // E012 requires 1 grain field.
        player.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        play_card("E012", &mut player).unwrap();
        assert_eq!(player.card_points, 1);
        assert_eq!(player.unfenced_stable_capacity(), 2);
        player.farm[2].tile = Tile::Pasture { id: 0 };
        player.farm[2].stable = true;
        player.pastures.push(crate::model::Pasture {
            id: 0,
            cells: vec![2],
            animal: Some(Animal::Sheep),
            quantity: 6,
        });
        // 2 spaces x 2 (stable) + 2 (Animal Bedding) = 6.
        assert_eq!(player.pasture_capacity(&player.pastures[0]), 6);
    }
    #[test]
    fn e084_lets_one_sheep_breed_and_holds_one_sheep() {
        let mut player = Player::new(0, 0);
        play_card("E084", &mut player).unwrap();
        assert_eq!(player.sheep_breeding_threshold(), 1);
        let holding = card_animal_hold::holding(&player, "E084").expect("holding");
        assert_eq!(holding.capacity, SlotCapacity::Fixed(1));
        card_animal_hold::place(
            &mut player,
            "E084",
            Animal::Sheep,
            &verified_animal_holding_cards(),
        )
        .unwrap();
        assert_eq!(player.animal_count(Animal::Sheep), 1);
        // One sheep is enough for a birth while the card is played.
        let plan = crate::breeding::BreedingPlan {
            births: vec![crate::breeding::BirthChoice {
                species: Animal::Sheep,
                destination: crate::breeding::BirthDestination::Discard,
            }],
            before_birth: None,
            e090_plows: 0,
        };
        plan.apply(&mut player).unwrap();
        assert_eq!(player.animal_count(Animal::Sheep), 1);
        // Without the card the base rule of two still applies.
        let mut plain = Player::new(0, 0);
        assert!(
            plan.apply(&mut plain).is_err(),
            "one sheep cannot breed by the base rule"
        );
    }
    #[test]
    fn c086_grants_one_grain_that_holds_one_animal() {
        let mut player = Player::new(0, 0);
        play_card("C086", &mut player).unwrap();
        assert_eq!(player.supply.grain, 1);
        card_animal_hold::place(
            &mut player,
            "C086",
            Animal::Cattle,
            &verified_animal_holding_cards(),
        )
        .unwrap();
        assert_eq!(player.animal_count(Animal::Cattle), 1);
    }
    #[test]
    fn a086_room_holding_needs_no_choice() {
        let mut player = Player::new(0, 0);
        play_card("A086", &mut player).unwrap();
        // Two starting rooms hold one animal each, mixed types allowed.
        card_animal_hold::place(
            &mut player,
            "A086",
            Animal::Sheep,
            &verified_animal_holding_cards(),
        )
        .unwrap();
        card_animal_hold::place(
            &mut player,
            "A086",
            Animal::Boar,
            &verified_animal_holding_cards(),
        )
        .unwrap();
        assert_eq!(player.animal_total(), 2);
    }
    #[test]
    fn a086_grants_wood_or_grain_on_play() {
        let mut player = Player::new(0, 0);
        play_card("A086", &mut player).unwrap();
        // Deterministic default: first option (wood).
        assert_eq!(player.supply.wood, 1);
        assert_eq!(player.supply.grain, 0);
    }

    #[test]
    fn a086_interactive_play_offers_wood_or_grain_choice() {
        use crate::cards::card_set_for_game;
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Good, Space};
        use crate::pending::{PendingKind, PendingResolution, Transition};
        let set = card_set_for_game(2, true);
        assert!(set.definition("A086").is_some());
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 0xA086,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != "A086");
        }
        game.cards.undealt.retain(|id| id != "A086");
        game.public.active_player = 0;
        game.cards.hands[0].push("A086".into());
        let wood_before = game.public.players[0].supply.wood;
        let grain_before = game.public.players[0].supply.grain;
        let result = game
            .apply_with_decisions(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "A086".into(),
                },
            })
            .expect("A086 play starts");
        let Transition::Paused(offer) = result else {
            panic!("A086 must offer its choice, got {result:?}");
        };
        let PendingKind::ChooseGain {
            source_card,
            options,
        } = &offer.kind
        else {
            panic!("expected ChooseGain, got {:?}", offer.kind);
        };
        assert_eq!(source_card, "A086");
        assert_eq!(options.len(), 2);
        assert_eq!(options[1].good, Good::Grain);
        game.resolve_pending_and_resume(PendingResolution::ChooseGain {
            chosen: options[1].clone(),
        })
        .expect("choosing grain resolves");
        let player = &game.public.players[0];
        assert_eq!(player.supply.grain, grain_before + 1);
        assert_eq!(player.supply.wood, wood_before);
    }
}
