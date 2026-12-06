//! Cards whose own printed text turns them into a livestock holding space,
//! plus the passive pasture/breeding rule modifiers implemented on the same
//! common infrastructure.
//!
//! The mechanism lives in [`crate::card_animal_hold`]; this module only holds
//! the printed definitions. Every card here was checked against the ledger
//! `card_text` (the printed authority) and its `data/bga-card-specs` JSON.
//!
//! Implemented (18): A011, A086, A148, B011, B012, B086, B115, B148, C011,
//! C012, C086, D011, D086, D148, E011, E012, E084, E086.
//!
//! Deliberately NOT implemented: **C089 厩の親方** (Stable Master). Its two
//! printed halves both need an on-play player decision the work executor
//! cannot represent: "build exactly one stable for 1 wood" is an optional
//! build with a chosen site, and "exactly one of your unfenced stables holds
//! three animals of one species" needs a per-cell chosen-stable enhancement
//! (`Player::stable_capacity` is uniform). Approximating either half would
//! change the printed rules, so the card stays `not_started` and is tracked in
//! the follow-up Issue instead.

use crate::card_animal_hold::{SlotCapacity, SlotKind};
use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PassiveRule};
use crate::model::{Animal, Crop, Good};

/// The 18 animal-holding / pasture-rule cards implementable on the common
/// infrastructure.
pub fn verified_animal_holding_cards() -> Vec<CardDefinition> {
    vec![
        // A011 ぬかるんだ畑 (Mud Patch), minor, free: immediately gain 1 wild
        // boar; each unplanted field tile holds 1 wild boar.
        CardDefinition {
            id: "A011".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
            effects: vec![
                CardEffect::OnPlayGainAnimal {
                    animal: Animal::Boar,
                    amount: 1,
                },
                CardEffect::AnimalHolding {
                    kind: SlotKind::Mixed,
                    capacity: SlotCapacity::PerUnplantedField,
                    unused_food_yield: false,
                },
            ],
        },
        // A086 調教師 (Animal Tamer), occupation: immediately gain 1 wood or
        // 1 grain (the player's choice is action data, `OnPlayChoiceGain` as
        // with C007 刈り鋏); each room of the house holds 1 animal, species
        // may differ.
        CardDefinition {
            id: "A086".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
            effects: vec![
                CardEffect::OnPlayChoiceGain {
                    options: vec![
                        crate::cards::ChoiceGainOption {
                            good: Good::Wood,
                            amount: 1,
                            per_animal: None,
                        },
                        crate::cards::ChoiceGainOption {
                            good: Good::Grain,
                            amount: 1,
                            per_animal: None,
                        },
                    ],
                },
                CardEffect::AnimalHolding {
                    kind: SlotKind::Mixed,
                    capacity: SlotCapacity::PerRoom,
                    unused_food_yield: false,
                },
            ],
        },
        // A148 綿羊飼い (Woolgrower), occupation: this card holds sheep, up to
        // the number of completed feeding phases.
        CardDefinition {
            id: "A148".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AnimalHolding {
                    kind: SlotKind::Specific(Animal::Sheep),
                    capacity: SlotCapacity::PerFeedingPhase,
                    unused_food_yield: false,
                },
            ],
        },
        // B011 畝 (Feedyard), minor, 1 clay + 1 grain, 1 point: the card holds
        // mixed animals, one per pasture on the farm; after each harvest's
        // breeding phase the owner gains 1 food per unused spot on the card.
        CardDefinition {
            id: "B011".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Clay, 1), (Good::Grain, 1)],
            points: 1,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
            effects: vec![CardEffect::AnimalHolding {
                kind: SlotKind::Mixed,
                capacity: SlotCapacity::PerPasture,
                unused_food_yield: true,
            }],
        },
        // B012 家畜収容所 (Stockyard), minor, 1 wood + 1 stone, 1 point: the
        // card holds up to 3 animals of one species; it is not a pasture.
        CardDefinition {
            id: "B012".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1), (Good::Stone, 1)],
            points: 1,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
            effects: vec![
                CardEffect::AnimalHolding {
                    kind: SlotKind::SameSpecies,
                    capacity: SlotCapacity::Fixed(3),
                    unused_food_yield: false,
                },
            ],
        },
        // B086 トリュフ探し (Truffle Searcher), occupation: the card holds
        // boars, up to the number of completed feeding phases.
        CardDefinition {
            id: "B086".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
            effects: vec![
                CardEffect::AnimalHolding {
                    kind: SlotKind::Specific(Animal::Boar),
                    capacity: SlotCapacity::PerFeedingPhase,
                    unused_food_yield: false,
                },
            ],
        },
        // B115 板金工の親方 (Tinsmith Master), occupation: every pasture
        // without a stable holds one more animal; each sowing places one extra
        // crop per field (paid with one extra matching crop good).
        CardDefinition {
            id: "B115".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
            effects: vec![
                CardEffect::Passive {
                    rule: PassiveRule::PastureWithoutStableBonus(1),
                },
                CardEffect::Passive {
                    rule: PassiveRule::ExtraSowCropPerField(1),
                },
            ],
        },
        // B148 ペット仲買人 (Pet Broker), occupation: immediately gain 1 sheep;
        // the card holds one sheep per occupation in front of the owner.
        CardDefinition {
            id: "B148".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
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
        // C011 動物園 (Wildlife Reserve), minor, 2 wood, 1 point, requires 2
        // occupations: the card holds up to 1 sheep, 1 boar and 1 cattle.
        CardDefinition {
            id: "C011".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 2)],
            points: 1,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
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
        // C012 Cattle Farm, minor, 1 wood: the card holds cattle, one per
        // pasture on the farm.
        CardDefinition {
            id: "C012".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
            effects: vec![
                CardEffect::AnimalHolding {
                    kind: SlotKind::Specific(Animal::Cattle),
                    capacity: SlotCapacity::PerPasture,
                    unused_food_yield: false,
                },
            ],
        },
        // C086 家畜の餌係 (Livestock Feeder), occupation: immediately gain 1
        // grain; the card holds one animal of any species per grain in the
        // owner's supply, and those animals count as kept on the farm.
        CardDefinition {
            id: "C086".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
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
        // D011 芝生用肥料 (Lawn Fertilizer), minor, free: a 1-space pasture
        // holds 3 animals instead of 2 (6 instead of 4 with a stable).
        CardDefinition {
            id: "D011".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
            effects: vec![CardEffect::Passive {
                rule: PassiveRule::LawnFertilizer,
            }],
        },
        // D086 羊仲介者 (Sheep Agent), occupation: the card holds one sheep per
        // occupation in front of the owner (this card included) that cannot
        // already hold animals.
        CardDefinition {
            id: "D086".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
            effects: vec![
                CardEffect::AnimalHolding {
                    kind: SlotKind::Specific(Animal::Sheep),
                    capacity: SlotCapacity::PerOccupationWithoutHolding,
                    unused_food_yield: false,
                },
            ],
        },
        // D148 屋内飼育の専門家 (Domestician Expert), occupation: two sheep
        // per fence space between two orthogonally adjacent rooms.
        CardDefinition {
            id: "D148".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AnimalHolding {
                    kind: SlotKind::Specific(Animal::Sheep),
                    capacity: SlotCapacity::TwoSheepPerRoomGap,
                    unused_food_yield: false,
                },
            ],
        },
        // E011 ふれあい動物園 (Petting Zoo), minor, 1 wood: while a pasture is
        // orthogonally adjacent to the house, the card holds one animal per
        // room, species may differ.
        CardDefinition {
            id: "E011".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
            effects: vec![
                CardEffect::AnimalHolding {
                    kind: SlotKind::Mixed,
                    capacity: SlotCapacity::PerRoomWithAdjacentPasture,
                    unused_food_yield: false,
                },
            ],
        },
        // E012 家畜の寝床 (Animal Bedding), minor, free, 1 point, requires 1
        // grain field: an unfenced stable holds one extra animal; a pasture
        // containing a stable holds two extra animals.
        CardDefinition {
            id: "E012".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 1,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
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
        // E084 ドリーの母 (Dolly's Mother), minor, free, 1 point, requires 1
        // sheep: sheep need only one animal to breed, and the card holds 1
        // sheep.
        CardDefinition {
            id: "E084".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 1,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumAnimals {
                        animal: Animal::Sheep,
                        number: 1,
                    },
                },
                CardEffect::Passive {
                    rule: PassiveRule::SheepBreedingRequirement(1),
                },
                CardEffect::AnimalHolding {
                    kind: SlotKind::Specific(Animal::Sheep),
                    capacity: SlotCapacity::Fixed(1),
                    unused_food_yield: false,
                },
            ],
        },
        // E086 檻作り (Pen Builder), occupation: at any time the owner may
        // discard 1 wood from supply onto the card; the card holds two animals
        // of any species per wood placed there.
        CardDefinition {
            id: "E086".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
            effects: vec![
                CardEffect::AnimalHolding {
                    kind: SlotKind::Mixed,
                    capacity: SlotCapacity::TwoPerWoodOnCard,
                    unused_food_yield: false,
                },
            ],
        },
    ]
}
