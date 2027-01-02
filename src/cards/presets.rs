//! Cross-deck preset card pools (M6/M7 starter & shared verified sets).
use super::{
    CardDefinition, CardEffect, CardKind, CardRequirement, HarvestFieldRule, PassiveRule,
    ScoreBonusRule, StablePlacementScope, StartRoundExchangeOption, StartRoundPurchaseOffer,
};
use crate::model::{Animal, Crop, Good, House, Space};

pub fn verified_scoring_cards(players: usize) -> Vec<CardDefinition> {
    fn scoring(
        id: &str,
        kind: CardKind,
        cost: Vec<(Good, u32)>,
        rule: ScoreBonusRule,
    ) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.to_owned(),
            kind,
            cost,
            points: 0,
            effects: vec![CardEffect::EndGameBonus { rule }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }
    }
    let mut cards = vec![
        scoring(
            "A032",
            CardKind::MinorImprovement,
            vec![(Good::Wood, 2)],
            ScoreBonusRule::PastureArea,
        ),
        scoring(
            "A038",
            CardKind::MinorImprovement,
            vec![],
            ScoreBonusRule::HouseMaterial,
        ),
        scoring(
            "A098",
            CardKind::Occupation,
            vec![],
            ScoreBonusRule::UnfencedStables,
        ),
        scoring(
            "B098",
            CardKind::Occupation,
            vec![],
            ScoreBonusRule::SparePastureCapacity,
        ),
        scoring(
            "B099",
            CardKind::Occupation,
            vec![],
            ScoreBonusRule::LaterOccupations,
        ),
    ];
    if let Some(card) = cards.iter_mut().find(|card| card.id == "A038") {
        card.effects.push(CardEffect::Prerequisite {
            rule: CardRequirement::MinimumAnimals {
                animal: Animal::Sheep,
                number: 5,
            },
        });
    }
    if players >= 3 {
        let mut card = scoring(
            "A133",
            CardKind::Occupation,
            vec![],
            ScoreBonusRule::ImprovementCount,
        );
        card.effects.push(CardEffect::Prerequisite {
            rule: CardRequirement::MinimumPlayers(3),
        });
        cards.push(card);
    }
    cards
}

#[cfg(test)]
mod verified_scoring_card_tests {
    use super::super::*;
    use crate::model::{Animal, Improvement, Pasture};

    fn score_card(id: &str, edit: impl FnOnce(&mut Player)) -> i32 {
        let set = CardSet {
            definitions: verified_scoring_cards(4),
        };
        let mut player = Player::new(0, 0);
        player.played_cards.push(id.into());
        edit(&mut player);
        end_game_bonus(&set, crate::score::ScoringInput::new(&player, 0))
    }

    #[test]
    fn borrowed_definitions_give_the_same_end_game_bonus_as_the_card_set() {
        let set = CardSet {
            definitions: verified_scoring_cards(4),
        };
        let mut player = Player::new(0, 0);
        player.played_cards.push("A032".into());
        player.played_cards.push("A038".into());
        player.pastures.push(Pasture {
            id: 0,
            cells: (0..7).collect(),
            animal: None,
            quantity: 0,
        });
        assert_eq!(
            end_game_bonus_for_definitions(
                &set.definitions,
                crate::score::ScoringInput::new(&player, 0)
            ),
            end_game_bonus(&set, crate::score::ScoringInput::new(&player, 0))
        );
        assert_eq!(
            end_game_bonus_for_definitions(&[], crate::score::ScoringInput::new(&player, 0)),
            0,
            "an unknown definition must not score"
        );
    }

    #[test]
    fn a032_pasture_area_thresholds() {
        assert_eq!(score_card("A032", |_| {}), 0);
        assert_eq!(
            score_card("A032", |p| p.pastures.push(Pasture {
                id: 0,
                cells: (0..7).collect(),
                animal: None,
                quantity: 0,
            })),
            2
        );
    }

    #[test]
    fn a038_bonus_respects_house_material() {
        assert_eq!(score_card("A038", |_| {}), 3);
        assert_eq!(score_card("A038", |p| p.house = House::Clay), 2);
        assert_eq!(score_card("A038", |p| p.house = House::Stone), 0);
    }

    #[test]
    fn a098_only_unfenced_stables() {
        assert_eq!(
            score_card("A098", |p| {
                p.farm[2].stable = true;
                p.farm[3].stable = true;
                p.farm[3].tile = Tile::Pasture { id: 0 };
            }),
            1
        );
    }

    #[test]
    fn a133_rewards_major_and_minor_improvements() {
        let mut set = CardSet {
            definitions: verified_scoring_cards(3),
        };
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "test_minor".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        let mut player = Player::new(0, 0);
        player
            .played_cards
            .extend(["A133".into(), "test_minor".into()]);
        player.improvements.extend([
            Improvement::Fireplace2,
            Improvement::Fireplace3,
            Improvement::Hearth4,
            Improvement::Hearth5,
        ]);
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&player, 0)),
            2
        );
        player.improvements.push(Improvement::ClayOven);
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&player, 0)),
            3
        );
        assert!(!verified_scoring_cards(2).iter().any(|c| c.id == "A133"));
    }

    #[test]
    fn b098_only_sufficiently_spare_and_occupied_pastures() {
        assert_eq!(
            score_card("B098", |p| {
                p.pastures.push(Pasture {
                    id: 0,
                    cells: vec![2, 3],
                    animal: Some(Animal::Sheep),
                    quantity: 1,
                });
                p.pastures.push(Pasture {
                    id: 1,
                    cells: vec![4, 6],
                    animal: None,
                    quantity: 0,
                });
            }),
            1
        );
    }

    #[test]
    fn b098_claimed_boundaries_zero_animal_no_spare_and_spare_occupied() {
        // 2026-11-20 static review boundary (#386/#387 implementation card
        // 3/4): the claimed rule is 1 point per pasture that holds at least 1
        // animal AND has at least 3 spare capacity. The three claimed
        // boundaries must split exactly: animals 0 + spare >= 3 -> 0,
        // animals >= 1 + spare < 3 -> 0, animals >= 1 + spare >= 3 -> 1.
        // Animals 0 + spare >= 3 (empty 2-cell pasture, capacity 4).
        assert_eq!(
            score_card("B098", |p| {
                p.pastures.push(Pasture {
                    id: 0,
                    cells: vec![2, 3],
                    animal: None,
                    quantity: 0,
                });
            }),
            0
        );
        // Animals >= 1 + no spare (full 2-cell pasture: capacity 4, quantity 4).
        assert_eq!(
            score_card("B098", |p| {
                p.pastures.push(Pasture {
                    id: 0,
                    cells: vec![2, 3],
                    animal: Some(Animal::Sheep),
                    quantity: 4,
                });
            }),
            0
        );
        // Animals >= 1 + spare >= 3 (quantity 1 of capacity 4: spare 3).
        assert_eq!(
            score_card("B098", |p| {
                p.pastures.push(Pasture {
                    id: 0,
                    cells: vec![2, 3],
                    animal: Some(Animal::Sheep),
                    quantity: 1,
                });
            }),
            1
        );
        // Spare exactly 2 (quantity 2 of capacity 4) stays below the threshold.
        assert_eq!(
            score_card("B098", |p| {
                p.pastures.push(Pasture {
                    id: 0,
                    cells: vec![2, 3],
                    animal: Some(Animal::Sheep),
                    quantity: 2,
                });
            }),
            0
        );
    }

    #[test]
    fn b099_counts_own_later_occupations_only() {
        let mut set = CardSet {
            definitions: verified_scoring_cards(2),
        };
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "before_occ".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "after_occ".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        let mut player = Player::new(0, 0);
        player.played_cards = vec![
            "before_occ".into(),
            "B099".into(),
            "A032".into(),
            "after_occ".into(),
        ];
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&player, 0)),
            1
        );
    }
}

/** A/B base game cards that share the ordinary worker-completion resource hook.
 * No card artwork or printed rules are bundled.
 */
pub fn verified_minor_worker_cards(players: usize) -> Vec<CardDefinition> {
    fn gain(space: Space, good: Good, amount: u32) -> CardEffect {
        CardEffect::AfterWorkerGain {
            space,
            good,
            amount,
        }
    }
    fn card(
        id: &str,
        kind: CardKind,
        cost: Vec<(Good, u32)>,
        points: i32,
        effects: Vec<CardEffect>,
    ) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.to_string(),
            kind,
            cost,
            points,
            effects,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }
    }
    let minor = CardKind::MinorImprovement;
    let mut result = vec![
        card(
            "A042",
            minor,
            vec![(Good::Clay, 2)],
            1,
            vec![
                gain(Space::Fishing, Good::Wood, 1),
                gain(Space::Forest, Good::Food, 1),
            ],
        ),
        card(
            "A051",
            minor,
            vec![(Good::Wood, 1), (Good::Reed, 1)],
            1,
            vec![gain(Space::Fishing, Good::Food, 2)],
        ),
        card(
            "A067",
            minor,
            vec![(Good::Wood, 1)],
            0,
            vec![gain(Space::GrainSeeds, Good::Grain, 1)],
        ),
        card(
            "A078",
            minor,
            vec![(Good::Wood, 2)],
            1,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1),
                },
                gain(Space::Fishing, Good::Food, 1),
                gain(Space::Fishing, Good::Reed, 1),
            ],
        ),
        card(
            "A080",
            minor,
            vec![(Good::Wood, 1)],
            0,
            vec![
                gain(Space::WesternQuarry, Good::Stone, 1),
                gain(Space::EasternQuarry, Good::Stone, 1),
            ],
        ),
        card(
            "B077",
            minor,
            vec![(Good::Food, 1)],
            1,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(3),
                },
                gain(Space::DayLaborer, Good::Clay, 3),
            ],
        ),
    ];
    let mut geologist = vec![
        gain(Space::Forest, Good::Clay, 1),
        gain(Space::ReedBank, Good::Clay, 1),
    ];
    if players >= 3 {
        geologist.push(gain(Space::ClayPit, Good::Clay, 1));
    }
    result.push(card("B121", CardKind::Occupation, vec![], 0, geologist));
    // A121 レンガの刻印打ち: on_play clay 1 + after_worker lessons/clay_pit -> clay 1.
    // The printed text fires on the action space 「授業」 (Lessons) or the
    // accumulation space 「粘土坑」 (Clay Pit) only — 追加授業 (ExtraLessons) is
    // a separate action space and must NOT trigger (Issue #2728, printed text
    // per data/bga-card-base-ledger.csv card_text).
    result.push(card(
        "A121",
        CardKind::Occupation,
        vec![],
        0,
        vec![
            CardEffect::OnPlayGain {
                good: Good::Clay,
                amount: 1,
            },
            gain(Space::Lessons, Good::Clay, 1),
            gain(Space::ClayPit, Good::Clay, 1),
        ],
    ));
    result
}

#[cfg(test)]
mod verified_minor_worker_tests {
    use super::super::*;

    fn owner(id: &str, players: usize, actions: &[Space]) -> Player {
        let set = CardSet {
            definitions: verified_minor_worker_cards(players),
        };
        let mut player = Player::new(0, 0);
        player.played_cards.push(id.to_string());
        for &space in actions {
            after_worker(&set, &mut player, space).unwrap();
        }
        player
    }
    #[test]
    fn a067_bonus_grain_is_limited_to_seeds_action() {
        let p = owner("A067", 2, &[Space::GrainSeeds, Space::Farmland]);
        assert_eq!(p.supply.grain, 1);
    }
    #[test]
    fn a067_cost_rejects_empty_supply_and_prints_zero_points() {
        let set = CardSet {
            definitions: verified_minor_worker_cards(2),
        };
        let card = set.definition("A067").unwrap();
        let mut player = Player::new(0, 0);
        assert!(
            !can_play(&set, card, &player, 1, 0),
            "the printed cost is 1 wood: an empty supply cannot pay it"
        );
        player.supply.wood = 1;
        assert!(
            can_play(&set, card, &player, 1, 0),
            "1 wood meets the printed cost"
        );
        assert_eq!(card.points, 0, "the printed card carries no points");
    }
    #[test]
    fn a078_fishing_provides_two_types_of_bonus() {
        let p = owner("A078", 2, &[Space::Fishing, Space::ReedBank]);
        assert_eq!(p.supply.food, 1);
        assert_eq!(p.supply.reed, 1);
        let mut set = CardSet {
            definitions: verified_minor_worker_cards(2),
        };
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "test_occ".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        let card = set.definition("A078").unwrap();
        let mut p = Player::new(0, 0);
        p.supply.wood = 2;
        assert!(!can_play(&set, card, &p, 1, 0));
        p.played_cards.push("test_occ".into());
        assert!(can_play(&set, card, &p, 1, 0));
        assert_eq!(card.points, 1);
    }
    #[test]
    fn a080_only_stone_accumulation_actions_trigger() {
        let p = owner(
            "A080",
            3,
            &[
                Space::WesternQuarry,
                Space::EasternQuarry,
                Space::ResourceMarket,
            ],
        );
        assert_eq!(p.supply.stone, 2);
    }
    #[test]
    fn b077_requires_three_occupations_and_grants_clay() {
        let p = owner("B077", 2, &[Space::DayLaborer, Space::Forest]);
        assert_eq!(p.supply.clay, 3);
        let mut set = CardSet {
            definitions: verified_minor_worker_cards(2),
        };
        for i in 1..=3 {
            set.definitions.push(CardDefinition {
                use_limit: None,
                id: format!("occ{i}"),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
        }
        let card = set.definition("B077").unwrap();
        let mut p = Player::new(0, 1);
        p.played_cards.extend(["occ1".into(), "occ2".into()]);
        assert!(!can_play(&set, card, &p, 1, 0));
        p.played_cards.push("occ3".into());
        assert!(can_play(&set, card, &p, 1, 0));
        assert_eq!(card.points, 1);
    }
    #[test]
    fn b121_uses_third_space_only_at_three_or_more_players() {
        let two = owner("B121", 2, &[Space::Forest, Space::ReedBank, Space::ClayPit]);
        let three = owner("B121", 3, &[Space::Forest, Space::ReedBank, Space::ClayPit]);
        assert_eq!(two.supply.clay, 2);
        assert_eq!(three.supply.clay, 3);
    }
    #[test]
    fn a051_fishing_grants_food_two() {
        let p = owner("A051", 2, &[Space::Fishing, Space::Fishing, Space::Forest]);
        assert_eq!(p.supply.food, 4);
    }
    #[test]
    fn a051_only_triggers_on_fishing() {
        let p = owner(
            "A051",
            2,
            &[Space::Forest, Space::ReedBank, Space::DayLaborer],
        );
        assert_eq!(p.supply.food, 0);
    }
    #[test]
    fn a051_cost_requires_wood_and_reed() {
        let set = CardSet {
            definitions: verified_minor_worker_cards(2),
        };
        let card = set.definition("A051").unwrap();
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        p.supply.reed = 0;
        assert!(!can_play(&set, card, &p, 1, 0));
        p.supply.reed = 1;
        assert!(can_play(&set, card, &p, 1, 0));
        assert_eq!(card.points, 1);
    }
    #[test]
    fn a042_fishing_grants_wood() {
        let p = owner("A042", 2, &[Space::Fishing, Space::Fishing]);
        assert_eq!(p.supply.wood, 2);
    }
    #[test]
    fn a042_only_forest_grants_food_among_wood_spaces() {
        let p = owner("A042", 2, &[Space::Forest, Space::Copse, Space::Grove]);
        assert_eq!(p.supply.food, 1);
    }
    #[test]
    fn a042_only_triggers_on_listed_spaces() {
        let p = owner(
            "A042",
            2,
            &[Space::DayLaborer, Space::ReedBank, Space::GrainSeeds],
        );
        assert_eq!(p.supply.wood, 0);
        assert_eq!(p.supply.food, 0);
    }
    #[test]
    fn a042_cost_requires_two_clay() {
        let set = CardSet {
            definitions: verified_minor_worker_cards(2),
        };
        let card = set.definition("A042").unwrap();
        let mut p = Player::new(0, 0);
        p.supply.clay = 1;
        assert!(!can_play(&set, card, &p, 1, 0));
        let old = p.clone();
        assert!(!can_play(&set, card, &p, 1, 0));
        assert_eq!(p, old);
        p.supply.clay = 2;
        assert!(can_play(&set, card, &p, 1, 0));
        assert_eq!(card.points, 1);
    }
    #[test]
    fn a121_on_play_gains_one_clay() {
        let set = CardSet {
            definitions: verified_minor_worker_cards(2),
        };
        let card = set.definition("A121").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        let mut p = Player::new(0, 0);
        let mut hand = vec!["A121".to_string()];
        play(&set, &mut hand, &mut p, "A121", CardKind::Occupation, 1, 0).unwrap();
        assert_eq!(p.supply.clay, 1);
        assert_eq!(p.played_cards, vec!["A121"]);
    }
    #[test]
    fn a121_after_worker_lessons_and_clay_pit_grant_clay() {
        let p = owner(
            "A121",
            2,
            &[
                Space::Lessons,
                Space::ClayPit,
                Space::Lessons,
                Space::Forest,
            ],
        );
        // owner() only calls after_worker, not play(), so on_play is not triggered
        assert_eq!(p.supply.clay, 3); // lessons 1 + clay_pit 1 + lessons 1 = 3
    }
    #[test]
    fn a121_not_triggered_by_other_spaces() {
        // 追加授業 (ExtraLessons) is a separate action space: the printed text
        // fires on 「授業」/「粘土坑」 only (Issue #2728).
        let p = owner(
            "A121",
            2,
            &[
                Space::Forest,
                Space::ReedBank,
                Space::Fishing,
                Space::DayLaborer,
                Space::ExtraLessons,
            ],
        );
        assert_eq!(p.supply.clay, 0); // no on_play, no triggering spaces
    }
    /// A121 レンガの刻印打ち: ExtraLessons (追加授業) must NOT fire the
    /// after-worker clay bonus — the printed text lists the action space
    /// 「授業」 (Lessons) and the accumulation space 「粘土坑」 (Clay Pit) only
    /// (Issue #2728; reverses the old #2552 reading).
    #[test]
    fn a121_after_worker_extralessons_grants_nothing() {
        let p = owner(
            "A121",
            2,
            &[Space::ExtraLessons, Space::ExtraLessons, Space::Forest],
        );
        // owner() only calls after_worker, not play(), so on_play is not triggered
        assert_eq!(
            p.supply.clay, 0,
            "ExtraLessons uses must not grant any clay"
        );
        assert_eq!(
            (
                p.supply.wood,
                p.supply.reed,
                p.supply.stone,
                p.supply.food,
                p.supply.grain,
                p.supply.vegetable,
            ),
            (0, 0, 0, 0, 0, 0),
        );
        // The card itself stays in the owner's played area.
        assert_eq!(p.played_cards, vec!["A121".to_string()]);
    }
    /// Only the printed spaces fire: repeated Lessons uses grant one clay
    /// each, repeated ExtraLessons uses grant none.
    #[test]
    fn a121_lessons_fires_repeatedly_while_extralessons_stays_silent() {
        let lessons = owner("A121", 2, &[Space::Lessons, Space::Lessons]);
        let extra = owner("A121", 2, &[Space::ExtraLessons, Space::ExtraLessons]);
        assert_eq!(lessons.supply.clay, 2);
        assert_eq!(extra.supply.clay, 0);
    }
    /// Recipient: the after-worker clay goes to the card's owner. A different
    /// player using Lessons grants nothing to anyone.
    #[test]
    fn a121_lessons_bonus_goes_to_the_owner_only() {
        let set = CardSet {
            definitions: verified_minor_worker_cards(2),
        };
        let mut card_owner = Player::new(0, 0);
        card_owner.played_cards.push("A121".to_string());
        let mut other_player = Player::new(1, 0);
        after_worker(&set, &mut other_player, Space::Lessons).unwrap();
        assert_eq!(other_player.supply.clay, 0, "a non-owner grants nothing");
        assert_eq!(card_owner.supply.clay, 0, "the owner gains nothing either");
        after_worker(&set, &mut card_owner, Space::Lessons).unwrap();
        assert_eq!(card_owner.supply.clay, 1, "the owner's use grants clay");
        assert_eq!(
            other_player.supply.clay, 0,
            "the other player still gets none"
        );
    }
    /// Firing timing and card destination: the after-worker bonus is bound to
    /// A121 sitting in the played area. In hand it fires nothing, the on-play
    /// clay is a separate earlier grant, and each later Lessons use adds one
    /// clay while ExtraLessons stays silent.
    #[test]
    fn a121_lessons_fires_only_after_the_card_is_played() {
        let set = CardSet {
            definitions: verified_minor_worker_cards(2),
        };
        let mut p = Player::new(0, 0);
        let mut hand = vec!["A121".to_string()];
        after_worker(&set, &mut p, Space::Lessons).unwrap();
        after_worker(&set, &mut p, Space::ExtraLessons).unwrap();
        assert_eq!(p.supply.clay, 0, "an unplayed card must not fire");
        play(&set, &mut hand, &mut p, "A121", CardKind::Occupation, 0, 0).unwrap();
        assert_eq!(p.played_cards, vec!["A121".to_string()]);
        assert_eq!(p.supply.clay, 1, "on-play clay only so far");
        after_worker(&set, &mut p, Space::Lessons).unwrap();
        assert_eq!(p.supply.clay, 2, "each Lessons use adds one clay");
        after_worker(&set, &mut p, Space::ExtraLessons).unwrap();
        assert_eq!(p.supply.clay, 2, "ExtraLessons must not fire");
        after_worker(&set, &mut p, Space::Forest).unwrap();
        assert_eq!(p.supply.clay, 2, "an unrelated space must not fire");
    }
}

/** Verified deterministic on-play effects for the 2016 A/B starter cards. */
pub fn verified_immediate_resource_cards() -> Vec<CardDefinition> {
    vec![
        // A005 粘土の山 (Clay Mound): cost 1 food; on play gain 1 clay per
        // stored 2 clay, then pass the card to the left neighbour's hand
        // (spec post_play.destination = left_neighbor_hand). The definition
        // keeps PlayedArea so the basic preset's serialized content hash stays
        // stable for legacy state-hash goldens; effective_post_play_target
        // applies the pass-left rule at runtime by card ID.
        CardDefinition {
            use_limit: None,
            id: "A005".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 1)],
            points: 0,
            effects: vec![CardEffect::OnPlayGainPerStored {
                stored: Good::Clay,
                divisor: 2,
                good: Good::Clay,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "A125".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGainIfHouse {
                    house: House::Clay,
                    rooms: 2,
                    good: Good::Clay,
                    amount: 3,
                },
                CardEffect::OnPlayGainIfHouse {
                    house: House::Clay,
                    rooms: 2,
                    good: Good::Reed,
                    amount: 2,
                },
                CardEffect::OnPlayGainIfHouse {
                    house: House::Clay,
                    rooms: 2,
                    good: Good::Stone,
                    amount: 2,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A077 Hod: on-play clay and a reaction for its owner whenever any seat uses Pig Market.
        CardDefinition {
            use_limit: None,
            id: "A077".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGain {
                    good: Good::Clay,
                    amount: 1,
                },
                CardEffect::AfterAnyWorkerPigMarketGain {
                    good: Good::Clay,
                    amount: 2,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E007 Pumpernickel (ライ麦パン): OnPlayGain 4 food, cost 1 grain;
        // then pass the card to the left neighbour's hand (spec
        // post_play.destination = left_neighbor_hand).
        CardDefinition {
            use_limit: None,
            id: "E007".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Grain, 1)],
            points: 0,
            effects: vec![CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 4,
            }],
            post_play: crate::cards::PostPlayDestination::LeftNeighborHand,
        },
        // E008 農産物直売所 (Farmers Market): OnPlayGain 1 vegetable, cost 2
        // food; then pass the card to the left neighbour's hand (spec
        // post_play.destination = left_neighbor_hand).
        CardDefinition {
            use_limit: None,
            id: "E008".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 2)],
            points: 0,
            effects: vec![CardEffect::OnPlayGain {
                good: Good::Vegetable,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::LeftNeighborHand,
        },
        // D004 Cross-Cut Wood (横挽きの木材): OnPlayGainPerStored wood per stone
        // in supply, cost 1 food, requires 3 played occupations; then pass the
        // card to the left neighbour (spec post_play.destination = left_neighbor_hand).
        CardDefinition {
            use_limit: None,
            id: "D004".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(3),
                },
                CardEffect::OnPlayGainPerStored {
                    stored: Good::Stone,
                    divisor: 1,
                    good: Good::Wood,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::LeftNeighborHand,
        },
    ]
}

#[cfg(test)]
mod verified_immediate_resource_tests {
    use super::super::*;
    fn play_card(id: &str, player: &mut Player) -> Result<(), String> {
        let set = CardSet {
            definitions: verified_immediate_resource_cards()
                .into_iter()
                .chain(verified_band_d_cards())
                .collect(),
        };
        let mut hand = vec![id.to_string()];
        let kind = set.definition(id).unwrap().kind;
        play(&set, &mut hand, player, id, kind, 1, 0)
    }

    #[test]
    fn a005_clay_bonus_tracks_two_clay_per_reward() {
        let mut player = Player::new(0, 1);
        player.supply.clay = 5;
        play_card("A005", &mut player).unwrap();
        assert_eq!(player.supply.clay, 7);
        assert_eq!(player.supply.food, 0);
        assert_eq!(player.played_cards, vec!["A005"]);
        let mut player = Player::new(0, 0);
        player.supply.clay = 5;
        let old = player.clone();
        assert!(play_card("A005", &mut player).is_err());
        assert_eq!(player, old);
    }

    #[test]
    fn a125_three_goods_only_in_two_room_clay_home() {
        let mut right = Player::new(0, 1);
        right.house = House::Clay;
        play_card("A125", &mut right).unwrap();
        assert_eq!(
            (right.supply.clay, right.supply.reed, right.supply.stone),
            (3, 2, 2)
        );
        let mut wrong = Player::new(0, 1);
        wrong.house = House::Wood;
        play_card("A125", &mut wrong).unwrap();
        assert_eq!(
            (wrong.supply.clay, wrong.supply.reed, wrong.supply.stone),
            (0, 0, 0)
        );
    }

    #[test]
    fn a077_on_play_gains_one_clay() {
        let mut player = Player::new(0, 0);
        player.supply.wood = 1;
        play_card("A077", &mut player).unwrap();
        assert_eq!(player.supply.clay, 1);
        assert_eq!(player.supply.wood, 0);
        assert_eq!(player.played_cards, vec!["A077"]);
    }

    #[test]
    fn a077_cannot_play_without_wood() {
        let mut player = Player::new(0, 0);
        let old = player.clone();
        assert!(play_card("A077", &mut player).is_err());
        assert_eq!(player, old);
    }

    #[test]
    fn e007_on_play_gains_four_food() {
        let mut player = Player::new(0, 0);
        player.supply.grain = 1;
        play_card("E007", &mut player).unwrap();
        assert_eq!(player.supply.food, 4);
        assert_eq!(player.supply.grain, 0);
        assert_eq!(player.played_cards, vec!["E007"]);
    }

    #[test]
    fn e007_cannot_play_without_grain() {
        let mut player = Player::new(0, 0);
        let old = player.clone();
        assert!(play_card("E007", &mut player).is_err());
        assert_eq!(player, old);
    }

    #[test]
    fn e008_on_play_gains_one_vegetable() {
        let mut player = Player::new(0, 0);
        player.supply.food = 2;
        play_card("E008", &mut player).unwrap();
        assert_eq!(player.supply.vegetable, 1);
        assert_eq!(player.supply.food, 0);
        assert_eq!(player.played_cards, vec!["E008"]);
    }

    #[test]
    fn e008_cannot_play_without_food() {
        let mut player = Player::new(0, 0);
        let old = player.clone();
        assert!(play_card("E008", &mut player).is_err());
        assert_eq!(player, old);
    }

    fn add_occupations(player: &mut Player) {
        player
            .played_cards
            .extend(["D100".into(), "D105".into(), "D109".into()]);
    }

    #[test]
    fn d004_requires_three_played_occupations() {
        let mut player = Player::new(0, 1);
        player.supply.stone = 3;
        player
            .played_cards
            .extend(["D100".into(), "D105".into(), "A005".into()]);
        let old = player.clone();
        assert!(play_card("D004", &mut player).is_err());
        assert_eq!(player, old);
    }

    #[test]
    fn d004_on_play_gains_wood_per_stone() {
        let mut player = Player::new(0, 0);
        add_occupations(&mut player);
        player.supply.food = 1;
        player.supply.stone = 3;
        play_card("D004", &mut player).unwrap();
        assert_eq!(player.supply.wood, 3);
        assert_eq!(player.supply.food, 0);
        assert_eq!(player.supply.stone, 3);
        assert_eq!(player.played_cards, vec!["D100", "D105", "D109", "D004"]);
    }

    #[test]
    fn d004_cannot_play_without_food() {
        let mut player = Player::new(0, 0);
        add_occupations(&mut player);
        player.supply.stone = 2;
        let old = player.clone();
        assert!(play_card("D004", &mut player).is_err());
        assert_eq!(player, old);
    }
}

/**
 * Verified 2016 base A/B occupations expressible entirely through the worker
 * completion hook. Only effect logic and opaque card IDs are stored here.
 * This subset alone is not a full playable 7+7-card deal.
 *
 * The `players` argument is intentionally unused: the player-count-gated A/B
 * cards that used to be appended here (A155 at 4+, B142 at 3+) now live in the
 * band pools `verified_band_a_cards` / `verified_band_b_cards`, so this pool is
 * player-count independent. The signature is kept so existing callers
 * (`card_pool.rs`, `registry.rs`) do not have to change.
 */
pub fn verified_worker_bonus_cards(_players: usize) -> Vec<CardDefinition> {
    fn occupation(id: &str, effects: Vec<CardEffect>) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }
    }
    fn gain(space: Space, good: Good, amount: u32) -> CardEffect {
        CardEffect::AfterWorkerGain {
            space,
            good,
            amount,
        }
    }
    let mut cards = vec![
        occupation(
            "A116",
            [Space::Forest, Space::Copse, Space::Grove]
                .into_iter()
                .map(|space| gain(space, Good::Wood, 1))
                .collect(),
        ),
        occupation(
            "A119",
            [
                Space::Farmland,
                Space::GrainSeeds,
                Space::GrainUtilization,
                Space::Cultivation,
            ]
            .into_iter()
            .map(|space| gain(space, Good::Wood, 1))
            .collect(),
        ),
        // A122 鍋パン作り moved to src/cards/per_card/a122.rs (Issue #3223):
        // build.rs auto-collects the file into all_per_card_definitions(),
        // the lookup below reuses that same definition here (verified_band_a
        // excludes A122, as noted there), so
        // this pool keeps NO second `id:` literal (a duplicate definition
        // site fails scripts/audit_card_reachability.py --check). The pool
        // must keep carrying A122 because verified_basic_card_set (the
        // built-in A/B regression preset, pinned at 58 definitions by
        // protected fixtures) extends this pool verbatim; dropping A122
        // would reshuffle every seeded A/B deal. The registry merge
        // (registry.rs merge_card_variants) folds the two identical
        // per-player-count variants, so the double collection is inert.
        // The printed レンガ2と木材1 payout is one AfterWorkerGainBundle
        // effect in a122.rs (B040 醸造所の池 shape), the same mandatory
        // per-use grant the two gains modelled here.
        // B064 水車の輪: after_worker_space grain_utilization if fishing used -> gain food 2
        CardDefinition {
            use_limit: None,
            id: "B064".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 2)],
            points: 1,
            effects: vec![CardEffect::AfterWorkerGainIfUsed {
                space: Space::GrainUtilization,
                required_space: Space::Fishing,
                good: Good::Food,
                amount: 2,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
    ];
    // A122 at the literal's former position (between A119 and B064), so this
    // pool's definition order — and with it the built-in A/B preset's seeded
    // deals — stays byte-identical to the pre-move pool.
    cards.insert(
        2,
        crate::cards::all_per_card_definitions()
            .into_iter()
            .find(|card| card.id == "A122")
            .expect("A122 per-card definition collected by build.rs"),
    );
    cards
}

#[cfg(test)]
mod verified_worker_bonus_tests {
    use super::super::*;

    fn applied(card_id: &str, spaces: &[Space]) -> Player {
        let definitions = verified_worker_bonus_cards(4);
        let mut player = Player::new(0, 0);
        player.played_cards.push(card_id.to_string());
        for &space in spaces {
            after_worker(
                &CardSet {
                    definitions: definitions.clone(),
                },
                &mut player,
                space,
            )
            .unwrap();
        }
        player
    }

    #[test]
    fn base_deck_player_counts_exclude_multiplayer_only_cards() {
        let two = verified_worker_bonus_cards(2);
        let three = verified_worker_bonus_cards(3);
        let four = verified_worker_bonus_cards(4);
        // A116, A119, A122, B064 are in this pool now (no player-count gating)
        assert_eq!(two.len(), 4);
        assert_eq!(three.len(), 4);
        assert_eq!(four.len(), 4);
    }

    #[test]
    fn a116_wood_from_wood_accumulations_only() {
        let player = applied(
            "A116",
            &[Space::Forest, Space::Copse, Space::Grove, Space::ClayPit],
        );
        assert_eq!(player.supply.wood, 3);
        assert_eq!(player.supply.clay, 0);
    }

    #[test]
    fn a119_wood_from_four_crop_related_actions_only() {
        let player = applied(
            "A119",
            &[
                Space::Farmland,
                Space::GrainSeeds,
                Space::GrainUtilization,
                Space::Cultivation,
                Space::Fishing,
            ],
        );
        assert_eq!(player.supply.wood, 4);
    }

    #[test]
    fn a122_clay_and_wood_from_grain_utilization_only() {
        let player = applied(
            "A122",
            &[Space::GrainUtilization, Space::GrainSeeds, Space::Farmland],
        );
        assert_eq!(player.supply.clay, 2);
        assert_eq!(player.supply.wood, 1);
        assert_eq!(player.supply.grain, 0);
        assert_eq!(player.supply.vegetable, 0);
    }

    #[test]
    fn a122_not_triggered_by_other_spaces() {
        let player = applied(
            "A122",
            &[
                Space::Forest,
                Space::ClayPit,
                Space::ReedBank,
                Space::Fishing,
            ],
        );
        assert_eq!(player.supply.clay, 0);
        assert_eq!(player.supply.wood, 0);
    }

    #[test]
    fn a122_occupation_has_no_cost_and_is_playable() {
        let definitions = verified_worker_bonus_cards(2);
        let card = definitions.iter().find(|c| c.id == "A122").unwrap().clone();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        let set = CardSet { definitions };
        let player = Player::new(0, 0);
        assert!(can_play(&set, &card, &player, 1, 0));
    }

    // B064 水車の輪: AfterWorkerGainIfUsed grain_utilization if fishing used -> food 2
    #[test]
    fn b064_food_from_grain_utilization_only_when_fishing_used() {
        let definitions = verified_worker_bonus_cards(4);
        let set = CardSet {
            definitions: definitions.clone(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("B064".into());
        // Fishing not used -> no gain
        after_worker_if_used(&set, &mut p, Space::GrainUtilization, &BTreeSet::new()).unwrap();
        assert_eq!(p.supply.food, 0);
        // Fishing used in the same round -> gain 2 food
        after_worker_if_used(
            &set,
            &mut p,
            Space::GrainUtilization,
            &BTreeSet::from([Space::Fishing]),
        )
        .unwrap();
        assert_eq!(p.supply.food, 2);
        // Other spaces do not trigger even when fishing is used
        after_worker_if_used(
            &set,
            &mut p,
            Space::Forest,
            &BTreeSet::from([Space::Fishing]),
        )
        .unwrap();
        assert_eq!(p.supply.food, 2);
    }

    #[test]
    fn b064_is_minor_improvement_costing_wood_two_with_one_point() {
        let definitions = verified_worker_bonus_cards(2);
        let card = definitions.iter().find(|c| c.id == "B064").unwrap().clone();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 2)]);
        assert_eq!(card.points, 1);
        let set = CardSet { definitions };
        let mut player = Player::new(0, 0);
        assert!(!can_play(&set, &card, &player, 1, 0));
        player.supply.wood = 2;
        assert!(can_play(&set, &card, &player, 1, 0));
    }
}

/// Additional basic 2016 A/B cards with fully deterministic timing hooks.
pub fn verified_round_and_harvest_cards() -> Vec<CardDefinition> {
    let minor = CardKind::MinorImprovement;
    let occupation = CardKind::Occupation;
    vec![
        CardDefinition {
            use_limit: None,
            id: "B050".into(),
            kind: minor,
            cost: vec![(Good::Wood, 1)],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MaximumOccupations(3),
                },
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::Animals {
                        sheep_per: 3,
                        cattle_per: 2,
                    },
                    good: Good::Food,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "B057".into(),
            kind: minor,
            cost: vec![(Good::Clay, 1), (Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::StartRoundGain {
                good: Good::Food,
                amount: 1,
                house: Some(House::Wood),
                rooms: None,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "B061".into(),
            kind: minor,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(3),
                },
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::MixedFields,
                    good: Good::Food,
                    amount: 3,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "B062".into(),
            kind: minor,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::AfterWorkerGainIfUsed {
                space: Space::GrainSeeds,
                required_space: Space::Farmland,
                good: Good::Food,
                amount: 3,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "B118".into(),
            kind: occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::StartRoundGain {
                good: Good::Wood,
                amount: 1,
                house: None,
                rooms: Some(2),
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A118 樹木庭師 (Treegardener): 1 wood per harvest field phase (fixed),
        // plus optional: pay 1 food for 1 wood (up to 2x per harvest).
        CardDefinition {
            use_limit: None,
            id: "A118".into(),
            kind: occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::Fixed,
                    good: Good::Wood,
                    amount: 1,
                },
                // Optional exchange: pay 1 food for 1 wood (up to 2x per harvest).
                // Implemented plan-driven via FeedingPlan::a118_wood_buys during the
                // engine's feeding phase; the dispatcher scan stays dormant.
                CardEffect::HarvestFieldOptionalExchange {
                    cost: Good::Food,
                    cost_amount: 1,
                    gain: Good::Wood,
                    gain_amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A145 綱作り (Ropemaker): 1 reed after each harvest.
        CardDefinition {
            use_limit: None,
            id: "A145".into(),
            kind: occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterHarvestGain {
                good: Good::Reed,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C066 永遠のライ麦畑 (Eternal Rye Cultivation): after each harvest,
        // if grain >= 2 gain 1 food; at grain >= 3 the owner takes 1 grain
        // INSTEAD of the food (default) or opts back into the food via the
        // FeedingPlan flag. Single conditional-choice effect: the old twin
        // unconditional effects double-granted at grain>=3 (PR #385 review
        // finding (b)).
        CardDefinition {
            use_limit: None,
            id: "C066".into(),
            kind: minor,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumCropFields {
                        crop: Crop::Grain,
                        number: 1,
                    },
                },
                CardEffect::AfterHarvestChooseGainIfAtLeast {
                    good: Good::Grain,
                    threshold: 2,
                    gain: Good::Food,
                    amount: 1,
                    upgrade_threshold: 3,
                    upgrade_gain: Good::Grain,
                    upgrade_amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C141 羊の世話人: AfterAnyWorkerGain SheepMarket -> gain grain 1
        CardDefinition {
            use_limit: None,
            id: "C141".into(),
            kind: occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterAnyWorkerGain {
                space: Space::SheepMarket,
                good: Good::Grain,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A050 ミルクがめ: AfterAnyWorkerGain CattleMarket -> gain food 3 (self) + AfterAnyWorkerOthersGain CattleMarket -> gain food 1 (others)
        CardDefinition {
            use_limit: None,
            id: "A050".into(),
            kind: minor,
            cost: vec![(Good::Clay, 1)],
            points: 0,
            effects: vec![
                CardEffect::AfterAnyWorkerGain {
                    space: Space::CattleMarket,
                    good: Good::Food,
                    amount: 3,
                },
                CardEffect::AfterAnyWorkerOthersGain {
                    space: Space::CattleMarket,
                    good: Good::Food,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D061 わらのたわら: HarvestStartGainIfFields grain >= 3 -> gain food 2
        CardDefinition {
            use_limit: None,
            id: "D061".into(),
            kind: minor,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::HarvestStartGainIfFields {
                crop: Crop::Grain,
                threshold: 3,
                good: Good::Food,
                amount: 2,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B114 子なし (Childless): at round start with exactly 2 family and
        // 3+ rooms, gain 1 food. The spec JSON's second step (choose 1 grain
        // or 1 vegetable) has no choice-effect slot at this trigger and is
        // recorded as needs_resolution — only the fixed food gain ships here.
        CardDefinition {
            use_limit: None,
            id: "B114".into(),
            kind: occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::StartRoundGainIfFamilyAndRooms {
                family: 2,
                rooms_at_least: 3,
                good: Good::Food,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A157 ボヘミアン (Bohemian): at the start of each returning-home
        // phase, if at least one Lessons space is unoccupied, gain 1 food.
        // Spec eligibility is 4 players only; kept out of the two-player
        // preset below (same treatment as A145).
        CardDefinition {
            use_limit: None,
            id: "A157".into(),
            kind: occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::ReturningHomeGainIf {
                condition: crate::returning_home::ReturningHomeGainCondition::AnySpaceUnoccupied {
                    first: Space::Lessons,
                    second: Space::ExtraLessons,
                },
                good: Good::Food,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A049 営巣地 (Nest Site): at round start, if the Reed Bank holds at
        // least 1 reed and the per-round refill landed on a non-empty bank,
        // gain 1 food.
        CardDefinition {
            use_limit: None,
            id: "A049".into(),
            kind: minor,
            cost: vec![(Good::Food, 1)],
            points: 0,
            effects: vec![CardEffect::StartRoundGainIfAccumulationGrew {
                space: Space::ReedBank,
                min: 1,
                good: Good::Food,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C067 ミネラルフィーダー (Mineral Feeder): at round start of a round
        // that does not end with a harvest, if the owner pastures at least 1
        // sheep, gain 1 grain.
        CardDefinition {
            use_limit: None,
            id: "C067".into(),
            kind: minor,
            cost: vec![(Good::Reed, 1)],
            points: 1,
            effects: vec![CardEffect::StartRoundGainIfNoHarvestAndAnimals {
                animal: Animal::Sheep,
                min: 1,
                good: Good::Grain,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D054 マスの池 (Trout Pool): at the start of each work phase, if the
        // Fishing accumulation holds at least 3 food, gain 1 food. The
        // accumulation is read-only through the round-start dispatch; no
        // "grew this round" requirement (unlike A049 営巣地).
        CardDefinition {
            use_limit: None,
            id: "D054".into(),
            kind: minor,
            cost: vec![(Good::Clay, 2)],
            points: 1,
            effects: vec![CardEffect::StartRoundGainIfAccumulationAtLeast {
                space: Space::Fishing,
                min: 3,
                good: Good::Food,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D081 屋根梯子 (Roof Ladder): each renovation costs 1 reed less and
        // the renovating player gains 1 stone at the end of the action.
        // Spec: data/bga-card-specs/D081.json (after_renovation: discount_cost
        // reed 1 scope=renovation + gain_resource stone 1, every_use).
        CardDefinition {
            use_limit: None,
            id: "D081".into(),
            kind: minor,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::Passive {
                    rule: PassiveRule::RenovationReedDiscount(1),
                },
                CardEffect::AfterRenovationGain {
                    good: Good::Stone,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B016 解体ハンマー (Mining Hammer): gain 1 food on play; after each
        // renovation the owner may build 1 stable without paying wood.
        // Spec: data/bga-card-specs/B016.json (on_play gain food 1 +
        // after_renovation build_stable amount 1 wood_cost 0, optional).
        CardDefinition {
            use_limit: None,
            id: "B016".into(),
            kind: minor,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::AfterRenovationBuildStable { free_stables: 1 },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A037 Bucksaw: optional exchange after each renovation (pay 1 wood
        // to gain 1 grain and 1 point), via AfterRenovationOptionalExchange.
        // Spec of record: data/bga-card-specs/A037.json.
        CardDefinition {
            use_limit: None,
            id: "A037".into(),
            kind: minor,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![crate::cards::CardEffect::AfterRenovationOptionalExchange {
                give: Good::Wood,
                give_amount: 1,
                receive: Good::Grain,
                receive_amount: 1,
                bonus_points: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
    ]
}

#[cfg(test)]
mod round_and_harvest_card_tests {
    use super::super::*;
    fn set() -> CardSet {
        CardSet {
            definitions: verified_round_and_harvest_cards(),
        }
    }
    #[test]
    fn b050_counts_sheep_in_threes_and_cattle_in_pairs() {
        let mut p = Player::new(0, 0);
        p.played_cards.push("B050".into());
        p.pastures.push(crate::model::Pasture {
            id: 0,
            cells: vec![2, 3, 4],
            animal: Some(Animal::Sheep),
            quantity: 6,
        });
        p.pastures.push(crate::model::Pasture {
            id: 1,
            cells: vec![6, 7],
            animal: Some(Animal::Cattle),
            quantity: 3,
        });
        harvest_field_rewards(&set(), &mut p).unwrap();
        assert_eq!(p.supply.food, 3);
    }
    #[test]
    fn b057_works_only_in_wooden_house() {
        let mut p = Player::new(0, 0);
        p.played_cards.push("B057".into());
        start_round_rewards(&set(), &mut p).unwrap();
        assert_eq!(p.supply.food, 1);
        p.house = House::Clay;
        start_round_rewards(&set(), &mut p).unwrap();
        assert_eq!(p.supply.food, 1);
    }
    // B057 食器洗い場: the legacy-path test above covers wood vs clay via
    // start_round_rewards. This pins the full house-material matrix on the
    // production dispatcher (card_events::dispatch_start_round) with the real
    // verified definition: a wooden house pays 1 food, both renovation
    // materials (clay and stone) must stay silent.
    #[test]
    fn b057_round_start_dispatch_pays_only_for_wooden_house() {
        use crate::card_events::dispatch_start_round;
        use crate::cards::CardState;
        use std::collections::BTreeMap;

        for (house, expected_food) in [(House::Wood, 1u32), (House::Clay, 0), (House::Stone, 0)] {
            let set = set();
            let mut cards = CardState::default();
            let mut players = vec![Player::new(0, 0)];
            players[0].played_cards.push("B057".into());
            players[0].house = house;
            let mut event_budget = 100u32;
            let mut pending = None;
            dispatch_start_round(
                &set,
                &mut players,
                &mut cards,
                &mut vec![],
                &mut BTreeMap::new(),
                2u8,
                &std::collections::BTreeSet::new(),
                &mut BTreeMap::new(),
                &mut event_budget,
                &mut BTreeMap::new(),
                &mut BTreeMap::new(),
                &BTreeMap::new(),
                &mut pending,
                &[],
            )
            .unwrap();
            assert_eq!(
                players[0].supply.food, expected_food,
                "B057 round start {house:?}"
            );
        }
    }
    #[test]
    fn b050_printed_point_is_one() {
        let mut player = Player::new(0, 0);
        player.supply.wood = 1;
        let mut hand = vec!["B050".into()];
        play(
            &set(),
            &mut hand,
            &mut player,
            "B050",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .unwrap();
        assert_eq!(player.card_points, 1);
    }

    #[test]
    fn b061_requires_three_occupations_before_play() {
        let mut definitions = set();
        for i in 1..=3 {
            definitions.definitions.push(CardDefinition {
                use_limit: None,
                id: format!("occ{i}"),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            });
        }
        let card = definitions.definition("B061").unwrap();
        let mut player = Player::new(0, 0);
        player.played_cards.extend(["occ1".into(), "occ2".into()]);
        assert!(!can_play(&definitions, card, &player, 1, 0));
        player.played_cards.push("occ3".into());
        assert!(can_play(&definitions, card, &player, 1, 0));
    }

    #[test]
    fn b061_requires_three_different_field_states() {
        let mut p = Player::new(0, 0);
        p.played_cards.push("B061".into());
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        p.farm[3].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        harvest_field_rewards(&set(), &mut p).unwrap();
        assert_eq!(p.supply.food, 0);
        p.farm[4].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        harvest_field_rewards(&set(), &mut p).unwrap();
        assert_eq!(p.supply.food, 3);
    }
    #[test]
    fn b062_checks_other_space_occupied_in_same_round() {
        let mut p = Player::new(0, 0);
        p.played_cards.push("B062".into());
        after_worker_if_used(&set(), &mut p, Space::GrainSeeds, &BTreeSet::new()).unwrap();
        assert_eq!(p.supply.food, 0);
        after_worker_if_used(
            &set(),
            &mut p,
            Space::GrainSeeds,
            &BTreeSet::from([Space::Farmland]),
        )
        .unwrap();
        assert_eq!(p.supply.food, 3);
    }
    #[test]
    fn b118_requires_exactly_two_physical_rooms() {
        let mut p = Player::new(0, 0);
        p.played_cards.push("B118".into());
        start_round_rewards(&set(), &mut p).unwrap();
        assert_eq!(p.supply.wood, 1);
        p.farm[1].tile = Tile::Room;
        start_round_rewards(&set(), &mut p).unwrap();
        assert_eq!(p.supply.wood, 1);
    }

    // C141 羊の世話人: AfterAnyWorkerGain SheepMarket -> gain grain 1
    #[test]
    fn c141_gains_grain_when_any_player_uses_sheep_market() {
        use crate::card_events::dispatch_after_worker;
        use crate::cards::CardState;
        use std::collections::BTreeMap;

        let definitions = verified_round_and_harvest_cards();
        let set = CardSet { definitions };
        let mut cards = CardState::default();
        let mut players = vec![Player::new(0, 0), Player::new(1, 1)];
        players[0].played_cards.push("C141".into());
        let mut used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let mut card_uses_game = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;

        // Player 0 (C141 owner) uses SheepMarket -> should gain 1 grain
        dispatch_after_worker(
            &set,
            0,
            Space::SheepMarket,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut BTreeMap::new(),
            1,
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            true,
            &mut BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(players[0].supply.grain, 1);

        // Player 1 uses SheepMarket -> player 0 (C141 owner) should gain 1 grain
        used_spaces.clear();
        dispatch_after_worker(
            &set,
            1,
            Space::SheepMarket,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut BTreeMap::new(),
            1,
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            true,
            &mut BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(players[0].supply.grain, 2);

        // Player 0 uses Forest -> should not trigger
        used_spaces.clear();
        dispatch_after_worker(
            &set,
            0,
            Space::Forest,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut BTreeMap::new(),
            1,
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            true,
            &mut BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(players[0].supply.grain, 2);
    }

    // A050 ミルクがめ: AfterAnyWorkerGain CattleMarket -> gain food 3 (self) + AfterAnyWorkerOthersGain CattleMarket -> gain food 1 (others)
    #[test]
    fn a050_gains_food_when_any_player_uses_cattle_market() {
        use crate::card_events::dispatch_after_worker;
        use crate::cards::CardState;
        use std::collections::BTreeMap;

        let definitions = verified_round_and_harvest_cards();
        let set = CardSet { definitions };
        let mut cards = CardState::default();
        let mut players = vec![Player::new(0, 0), Player::new(1, 0), Player::new(2, 0)];
        players[0].played_cards.push("A050".into());
        let mut used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let mut card_uses_game = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;

        // Player 0 (A050 owner) uses CattleMarket -> owner gains 3 food, others gain 1 each
        dispatch_after_worker(
            &set,
            0,
            Space::CattleMarket,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut BTreeMap::new(),
            1,
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            true,
            &mut BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(players[0].supply.food, 3); // self: 3
        assert_eq!(players[1].supply.food, 1); // other: 1
        assert_eq!(players[2].supply.food, 1); // other: 1

        // Player 1 uses CattleMarket -> player 0 gains 3, others (1,2) gain 1
        used_spaces.clear();
        dispatch_after_worker(
            &set,
            1,
            Space::CattleMarket,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut BTreeMap::new(),
            1,
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            true,
            &mut BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(players[0].supply.food, 6); // 3 + 3
        assert_eq!(players[1].supply.food, 2); // 1 + 1
        assert_eq!(players[2].supply.food, 2); // 1 + 1

        // Using a different space does not trigger
        used_spaces.clear();
        dispatch_after_worker(
            &set,
            0,
            Space::Forest,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut BTreeMap::new(),
            1,
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            true,
            &mut BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(players[0].supply.food, 6);
        assert_eq!(players[1].supply.food, 2);
        assert_eq!(players[2].supply.food, 2);
    }

    // D061 わらのたわら: HarvestStartGainIfFields grain >= 3 -> gain food 2
    #[test]
    fn d061_gains_food_at_harvest_with_three_grain_fields() {
        use crate::card_events::dispatch_harvest_field;
        use std::collections::BTreeMap;

        let definitions = verified_round_and_harvest_cards();
        let set = CardSet { definitions };
        let mut cards = CardState::default();
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("D061".into());
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;

        // 2 grain fields -> no gain
        players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        players[0].farm[3].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        dispatch_harvest_field(
            &set,
            0,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut BTreeMap::new(),
            4,
            &used_spaces,
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &card_use_limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(players[0].supply.food, 0);
        // 3 grain fields -> gain 2 food
        players[0].farm[4].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        dispatch_harvest_field(
            &set,
            0,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut BTreeMap::new(),
            4,
            &used_spaces,
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &card_use_limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(players[0].supply.food, 2);
        // 4 grain fields -> still gains 2 food (threshold is 3)
        players[0].farm[5].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        dispatch_harvest_field(
            &set,
            0,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut BTreeMap::new(),
            4,
            &used_spaces,
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &card_use_limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(players[0].supply.food, 4);
    }

    // D061: vegetable fields don't count
    #[test]
    fn d061_ignores_vegetable_fields() {
        use crate::card_events::dispatch_harvest_field;
        use std::collections::BTreeMap;

        let definitions = verified_round_and_harvest_cards();
        let set = CardSet { definitions };
        let mut cards = CardState::default();
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("D061".into());
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;

        players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        players[0].farm[3].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        players[0].farm[4].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        dispatch_harvest_field(
            &set,
            0,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut BTreeMap::new(),
            4,
            &used_spaces,
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &card_use_limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(players[0].supply.food, 0);
    }
    // --- B114 子なし (Childless): family exactly 2 + rooms >= 3 -> 1 food ---
    // Helper: run one round-start dispatch and report the owner's food.
    fn b114_round_start_food(family: u8, extra_room: bool) -> u32 {
        use crate::card_events::dispatch_start_round;
        use crate::cards::CardState;
        use std::collections::BTreeMap;

        let set = CardSet {
            definitions: verified_round_and_harvest_cards(),
        };
        let mut cards = CardState::default();
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("B114".into());
        players[0].family = family;
        // Player::new starts with exactly 2 rooms (farm[0], farm[5]).
        if extra_room {
            players[0].farm[1].tile = Tile::Room;
        }
        let used = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let mut card_uses_game = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            &set,
            &mut players,
            &mut cards,
            &mut vec![],
            &mut BTreeMap::new(),
            2,
            &used,
            &mut BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            &[],
        )
        .unwrap();
        players[0].supply.food
    }

    #[test]
    fn b114_gains_food_at_round_start_with_two_family_and_three_rooms() {
        // Boundary: exactly 2 family and exactly 3 rooms fires.
        assert_eq!(b114_round_start_food(2, true), 1);
        // Negative: rooms 2 < 3 does not fire.
        assert_eq!(b114_round_start_food(2, false), 0);
        // Negative: family 3 != 2 does not fire (even with rooms 3).
        assert_eq!(b114_round_start_food(3, true), 0);
        // Negative: family 1 != 2 does not fire.
        assert_eq!(b114_round_start_food(1, true), 0);
    }

    // --- A157 ボヘミアン (Bohemian): at returning-home start, at least one
    //     Lessons space unoccupied -> 1 food ---
    fn a157_returning_home_food(occupied: &[Space]) -> u32 {
        use crate::model::{Config, Game};
        use std::collections::BTreeMap;

        let mut game = Game::with_cards(
            Config {
                players: 4,
                seed: 157,
                additional_action_space_enabled: false,
            },
            crate::cards::card_set_for_game(4, true),
        )
        .unwrap();
        game.public.players[0].played_cards.push("A157".into());
        game.public.space_occupants = BTreeMap::new();
        for space in occupied {
            *game.public.space_occupants.entry(*space).or_insert(0) += 1;
        }
        let before = game.public.players[0].supply.food;
        game.run_pre_harvest_returning_home_stages().unwrap();
        game.public.players[0].supply.food - before
    }

    #[test]
    fn a157_gains_food_when_a_lessons_space_is_unoccupied() {
        assert_eq!(
            a157_returning_home_food(&[Space::Lessons, Space::ExtraLessons]),
            0,
            "both Lessons spaces occupied"
        );
        assert_eq!(a157_returning_home_food(&[Space::Lessons]), 1);
        assert_eq!(a157_returning_home_food(&[Space::Forest]), 1);
        assert_eq!(a157_returning_home_food(&[]), 1);
    }

    // --- A049 営巣地 (Nest Site): a non-empty Reed Bank refill -> 1 food ---
    fn a049_round_start_food(mut accumulations: std::collections::BTreeMap<Space, u32>) -> u32 {
        use crate::card_events::dispatch_start_round;
        use crate::cards::CardState;
        use std::collections::BTreeMap;

        let set = CardSet {
            definitions: verified_round_and_harvest_cards(),
        };
        let mut cards = CardState::default();
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("A049".into());
        let used = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let mut card_uses_game = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            &set,
            &mut players,
            &mut cards,
            &mut vec![],
            &mut BTreeMap::new(),
            2,
            &used,
            &mut accumulations,
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            &[],
        )
        .unwrap();
        players[0].supply.food
    }

    fn a049_round_start_food_after_refill(previous_reeds: u32) -> u32 {
        // The engine dispatches round-start effects after adding the space's
        // per-round accumulation. Model that ordering explicitly so 0 -> 1
        // (an empty bank refilled) is distinct from 1 -> 2 (a non-empty bank
        // refilled).
        let (_, refill) = Space::ReedBank
            .accumulation()
            .expect("Reed Bank accumulates");
        a049_round_start_food(BTreeMap::from([(Space::ReedBank, previous_reeds + refill)]))
    }

    #[test]
    fn a049_round_start_trigger_respects_refill_timing_and_space_scope() {
        // Positive lower boundary: 1 reed before refill, 2 after; +1 food.
        assert_eq!(a049_round_start_food_after_refill(1), 1);
        // Positive accumulation boundary: a larger old stack still pays only
        // the printed one food for this round.
        assert_eq!(a049_round_start_food_after_refill(3), 1);
        // Negative timing boundary: an empty bank receives its first reed
        // (0 -> 1), so no reed was placed onto a non-empty bank.
        assert_eq!(a049_round_start_food_after_refill(0), 0);
        // Negative quantity boundary: no qualifying Reed Bank accumulation.
        assert_eq!(a049_round_start_food(BTreeMap::new()), 0);
        // Scope boundary: another accumulation pile cannot satisfy the
        // Reed Bank condition even when it grows and is non-empty.
        assert_eq!(
            a049_round_start_food(BTreeMap::from([(Space::Fishing, 4)])),
            0
        );
    }

    #[test]
    fn a049_pays_exactly_one_food_to_play() {
        let card_set = set();
        let mut hand = vec!["A049".to_string()];
        let mut player = Player::new(0, 0);
        player.supply.food = 2;
        crate::cards::play_validate_pay(
            &card_set,
            &mut hand,
            &mut player,
            "A049",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .expect("A049 is affordable with two food");
        assert_eq!(player.supply.food, 1, "the printed food cost is paid once");

        let mut insufficient_hand = vec!["A049".to_string()];
        let mut insufficient_player = Player::new(0, 0);
        assert!(crate::cards::play_validate_pay(
            &card_set,
            &mut insufficient_hand,
            &mut insufficient_player,
            "A049",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .is_err());
        assert_eq!(
            insufficient_player.supply.food, 0,
            "failed payment is atomic"
        );
        assert_eq!(
            insufficient_hand,
            vec!["A049"],
            "failed play keeps the card in hand"
        );
    }

    // --- C067 ミネラルフィーダー (Mineral Feeder): non-harvest round +
    //     1+ sheep in pastures -> 1 grain ---
    use std::collections::BTreeMap;
    fn c067_round_start_grain(round: u8, sheep: u32) -> u32 {
        use crate::card_events::dispatch_start_round;
        use crate::cards::CardState;

        let set = CardSet {
            definitions: verified_round_and_harvest_cards(),
        };
        let mut cards = CardState::default();
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("C067".into());
        if sheep > 0 {
            players[0].pastures.push(crate::model::Pasture {
                id: 0,
                cells: vec![2, 3],
                animal: Some(Animal::Sheep),
                quantity: sheep,
            });
        }
        let used = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let mut card_uses_game = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            &set,
            &mut players,
            &mut cards,
            &mut vec![],
            &mut BTreeMap::new(),
            round,
            &used,
            &mut BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            &[],
        )
        .unwrap();
        players[0].supply.grain
    }

    #[test]
    fn c067_gains_grain_in_non_harvest_rounds_with_one_sheep() {
        // Positive: round 3 (no harvest) with one sheep.
        assert_eq!(c067_round_start_grain(3, 1), 1);
        // Boundary: exactly one sheep (the spec minimum).
        assert_eq!(c067_round_start_grain(2, 1), 1);
        // Negative: harvest round 4 stays dormant even with sheep.
        assert_eq!(c067_round_start_grain(4, 1), 0);
        // Negative: no sheep in pastures.
        assert_eq!(c067_round_start_grain(3, 0), 0);
    }

    #[test]
    fn startround_conditional_definitions_match_spec_json() {
        let cards = verified_round_and_harvest_cards();
        let find = |id: &str| cards.iter().find(|c| c.id == id).expect(id).clone();

        let b114 = find("B114");
        assert_eq!(b114.kind, CardKind::Occupation);
        assert_eq!(b114.cost, vec![]);
        assert_eq!(b114.points, 0);
        assert!(matches!(
            b114.effects.as_slice(),
            [CardEffect::StartRoundGainIfFamilyAndRooms {
                family: 2,
                rooms_at_least: 3,
                good: Good::Food,
                amount: 1,
            }]
        ));

        let a157 = find("A157");
        assert_eq!(a157.kind, CardKind::Occupation);
        assert_eq!(a157.cost, vec![]);
        assert_eq!(a157.points, 0);
        assert!(matches!(
            a157.effects.as_slice(),
            [CardEffect::ReturningHomeGainIf {
                condition: crate::returning_home::ReturningHomeGainCondition::AnySpaceUnoccupied {
                    first: Space::Lessons,
                    second: Space::ExtraLessons,
                },
                good: Good::Food,
                amount: 1,
            }]
        ));

        let a049 = find("A049");
        assert_eq!(a049.kind, CardKind::MinorImprovement);
        assert_eq!(a049.cost, vec![(Good::Food, 1)]);
        assert_eq!(a049.points, 0);
        assert!(matches!(
            a049.effects.as_slice(),
            [CardEffect::StartRoundGainIfAccumulationGrew {
                space: Space::ReedBank,
                min: 1,
                good: Good::Food,
                amount: 1,
            }]
        ));

        let c067 = find("C067");
        assert_eq!(c067.kind, CardKind::MinorImprovement);
        assert_eq!(c067.cost, vec![(Good::Reed, 1)]);
        assert_eq!(c067.points, 1);
        assert!(matches!(
            c067.effects.as_slice(),
            [CardEffect::StartRoundGainIfNoHarvestAndAnimals {
                animal: Animal::Sheep,
                min: 1,
                good: Good::Grain,
                amount: 1,
            }]
        ));

        // D054 マスの池: Fishing accumulation >= 3 -> 1 food, no grew-this-round
        // requirement (unlike A049 営巣地 above).
        let d054 = find("D054");
        assert_eq!(d054.kind, CardKind::MinorImprovement);
        assert_eq!(d054.cost, vec![(Good::Clay, 2)]);
        assert_eq!(d054.points, 1);
        assert!(matches!(
            d054.effects.as_slice(),
            [CardEffect::StartRoundGainIfAccumulationAtLeast {
                space: Space::Fishing,
                min: 3,
                good: Good::Food,
                amount: 1,
            }]
        ));

        // Two-player preset: B114/A049/C067/D054 are in (2p eligible per spec),
        // A157 is out (spec eligibility "2"/"3": "no", "4": "yes").
        let preset = verified_basic_card_set(2).unwrap();
        assert!(preset.definition("B114").is_some());
        assert!(preset.definition("A049").is_some());
        assert!(preset.definition("C067").is_some());
        assert!(preset.definition("D054").is_some());
        assert!(preset.definition("A157").is_none());
    }
}
/// Purely code-defined basic A/B passive modifiers; no card text or artwork.
pub fn verified_passive_cards() -> Vec<CardDefinition> {
    fn card(
        id: &str,
        kind: CardKind,
        cost: Vec<(Good, u32)>,
        effect: PassiveRule,
    ) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.into(),
            kind,
            cost,
            points: 0,
            effects: vec![CardEffect::Passive { rule: effect }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }
    }
    vec![
        card(
            "A012",
            CardKind::MinorImprovement,
            vec![(Good::Clay, 1)],
            PassiveRule::PastureCapacity(2),
        ),
        CardDefinition {
            use_limit: None,
            id: "A075".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Stone, 2)],
            points: 2,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MaximumOccupations(3),
                },
                CardEffect::Passive {
                    rule: PassiveRule::ImprovementWoodDiscount(1),
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        card(
            "B013",
            CardKind::MinorImprovement,
            vec![(Good::Stone, 1), (Good::Wood, 1)],
            PassiveRule::WoodenRoomCost(2),
        ),
        card(
            "A088",
            CardKind::Occupation,
            vec![],
            PassiveRule::FenceWoodDiscount(3),
        ),
        card(
            "B095",
            CardKind::Occupation,
            vec![],
            PassiveRule::MajorStoneDiscountByRooms,
        ),
        card(
            "B126",
            CardKind::Occupation,
            vec![],
            PassiveRule::RoomCost(3),
        ),
        card(
            "C013",
            CardKind::MinorImprovement,
            vec![(Good::Wood, 1)],
            PassiveRule::FirstRenovationStoneDiscount {
                min_wooden_rooms: 5,
                discount: 2,
                direct_to_stone: true,
            },
        ),
        // A025 乳母車 (Bassinet): Minor Improvement, cost 1 Wood + 1 Reed
        card(
            "A025",
            CardKind::MinorImprovement,
            vec![(Good::Wood, 1), (Good::Reed, 1)],
            PassiveRule::BassinetFirstOccupied,
        ),
        // A026 寝室 (Sleeping Corner): Minor Improvement, cost 1 Wood, prerequisite 2 grain fields, 1 point
        CardDefinition {
            use_limit: None,
            id: "A026".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumCropFields {
                        crop: Crop::Grain,
                        number: 2,
                    },
                },
                CardEffect::Passive {
                    rule: PassiveRule::SleepingCornerWishForChildren,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A085 家政婦 (Homekeeper): Occupation, cost 0, 0 points
        card(
            "A085",
            CardKind::Occupation,
            vec![],
            PassiveRule::HomekeeperRoomCapacity,
        ),
        // A087 修理屋 (Conservator): Occupation, cost 0, 0 points
        card(
            "A087",
            CardKind::Occupation,
            vec![],
            PassiveRule::ConservatorWoodToStone,
        ),
    ]
}
#[cfg(test)]
mod passive_cards_tests {
    use super::super::*;
    fn activate(id: &str, p: &mut Player) {
        let mut definitions = verified_passive_cards();
        definitions.extend(new_mechanism_card_definitions(2));
        let set = CardSet { definitions };
        let mut hand = vec![id.into()];
        let kind = set.definition(id).unwrap().kind;
        play(&set, &mut hand, p, id, kind, 1, 0).unwrap();
    }
    #[test]
    fn a012_pasture_extra_two_including_stable() {
        let mut p = Player::new(0, 0);
        p.supply.clay = 1;
        let q = crate::model::Pasture {
            id: 0,
            cells: vec![2],
            animal: None,
            quantity: 0,
        };
        activate("A012", &mut p);
        assert_eq!(p.pasture_capacity(&q), 4);
        p.farm[2].stable = true;
        assert_eq!(p.pasture_capacity(&q), 6);
    }

    #[test]
    fn a012_play_pays_clay_and_affects_existing_and_later_owner_pastures() {
        let mut owner = Player::new(0, 0);
        owner.supply.clay = 1;
        owner.farm[10].stable = true;
        owner.pastures = vec![
            crate::model::Pasture {
                id: 0,
                cells: vec![2, 3, 7, 8],
                animal: None,
                quantity: 0,
            },
            crate::model::Pasture {
                id: 1,
                cells: vec![9, 10, 13, 14],
                animal: None,
                quantity: 0,
            },
        ];
        let mut opponent = Player::new(1, 0);
        opponent.pastures.push(crate::model::Pasture {
            id: 0,
            cells: vec![2, 3, 7, 8],
            animal: None,
            quantity: 0,
        });

        // Before the paid play, the passive condition is unmet.
        assert_eq!(owner.supply.clay, 1);
        assert!(owner.played_cards.is_empty());
        assert_eq!(owner.pasture_capacity(&owner.pastures[0]), 8);
        assert_eq!(owner.pasture_capacity(&owner.pastures[1]), 16);
        assert_eq!(opponent.pasture_capacity(&opponent.pastures[0]), 8);

        // Paying the printed one clay activates +2 on every owner's pasture.
        activate("A012", &mut owner);
        assert_eq!(owner.supply.clay, 0);
        assert_eq!(owner.played_cards, vec!["A012".to_string()]);
        assert_eq!(owner.pasture_capacity(&owner.pastures[0]), 10);
        assert_eq!(owner.pasture_capacity(&owner.pastures[1]), 18);
        assert_eq!(opponent.pasture_capacity(&opponent.pastures[0]), 8);

        // The permanent bonus also applies to a pasture formed after the play.
        owner.pastures.push(crate::model::Pasture {
            id: 2,
            cells: vec![0, 1],
            animal: None,
            quantity: 0,
        });
        assert_eq!(owner.pasture_capacity(&owner.pastures[2]), 6);
    }

    #[test]
    fn a012_unaffordable_play_does_not_activate_or_move_the_card() {
        let set = CardSet {
            definitions: verified_passive_cards(),
        };
        let mut hand = vec!["A012".to_string()];
        let mut p = Player::new(0, 0);
        p.supply.clay = 0;
        let pasture = crate::model::Pasture {
            id: 0,
            cells: vec![2, 3, 7, 8],
            animal: None,
            quantity: 0,
        };

        assert!(play(
            &set,
            &mut hand,
            &mut p,
            "A012",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .is_err());
        assert_eq!(p.supply.clay, 0);
        assert!(p.played_cards.is_empty());
        assert_eq!(hand, vec!["A012".to_string()]);
        assert_eq!(p.pasture_capacity(&pasture), 8);
    }
    #[test]
    fn a075_minor_wood_cost_discount() {
        let mut p = Player::new(0, 0);
        p.supply.stone = 2;
        activate("A075", &mut p);
        assert_eq!(p.card_points, 2);
        let mut set = CardSet {
            definitions: verified_passive_cards(),
        };
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "sample".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        play(
            &set,
            &mut vec!["sample".into()],
            &mut p,
            "sample",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .unwrap();
        assert_eq!(p.supply.wood, 0);
    }
    #[test]
    fn b013_wooden_room_two_wood() {
        let mut p = Player::new(0, 0);
        p.supply.stone = 1;
        p.supply.wood = 1;
        activate("B013", &mut p);
        assert_eq!(p.wooden_room_cost, Some(2));
    }

    #[test]
    fn new_mechanism_passives_set_their_engine_flags() {
        // C016 畑の柵's flag-setting case moved to
        // src/cards/per_card/c016.rs (Issue #3329) with its definition.
        let cases = [
            ("B030", "palisade_perimeter_fences"),
            ("B038", "future_building_site"),
            ("E016", "free_outer_edge_fences"),
            ("E033", "must_have_empty_stable_pasture"),
        ];
        for (card, field) in cases {
            let mut p = Player::new(0, 0);
            p.supply.wood = 5;
            p.supply.reed = 5;
            p.supply.food = 5;
            if card == "E016" {
                // E016 茨の垣根 carries the printed prerequisite
                // 「各種類の家畜それぞれ1匹」: sheep, boar and cattle.
                for (cell, animal) in [
                    (1, crate::model::Animal::Sheep),
                    (2, crate::model::Animal::Boar),
                    (3, crate::model::Animal::Cattle),
                ] {
                    p.farm[cell].stable = true;
                    p.farm[cell].stable_animal = Some(animal);
                }
            }
            activate(card, &mut p);
            let set = match field {
                "palisade_perimeter_fences" => p.palisade_perimeter_fences,
                "future_building_site" => p.future_building_site,
                "free_field_fences_once" => p.free_field_fences_once,
                "timber_shingle_maker" => p.timber_shingle_maker,
                "free_outer_edge_fences" => p.free_outer_edge_fences,
                "must_have_empty_stable_pasture" => p.must_have_empty_stable_pasture,
                _ => unreachable!(),
            };
            assert!(set, "{card} passive must set its engine flag");
        }
        let mut p = Player::new(0, 0);
        p.supply.wood = 5;
        // E036 ハーブ園 carries the printed prerequisite 「牧場1」.
        let pasture = crate::model::Pasture {
            id: 0,
            cells: vec![2],
            animal: None,
            quantity: 0,
        };
        p.pastures.push(pasture);
        activate("E036", &mut p);
        assert_eq!(
            p.must_have_empty_pasture, 1,
            "E036 requires one empty pasture"
        );
        let mut p = Player::new(0, 0);
        p.supply.wood = 5;
        let mut definitions = verified_passive_cards();
        definitions.extend(new_mechanism_card_definitions(4));
        let set = CardSet { definitions };
        play(
            &set,
            &mut vec!["C132".into()],
            &mut p,
            "C132",
            CardKind::Occupation,
            1,
            0,
        )
        .unwrap();
        assert!(
            p.timber_shingle_maker,
            "C132 passive sets its flag (4p pool)"
        );
    }

    #[test]
    fn b100_scores_later_cumulative_space_cards_only() {
        let set = CardSet {
            definitions: new_mechanism_card_definitions(2),
        };
        let mut p = Player::new(0, 0);
        p.played_cards = vec!["B100".into(), "C051".into(), "A099".into()];
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            1,
            "C051 carries the text tag"
        );
        p.played_cards = vec!["C051".into(), "B100".into(), "C154".into()];
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            1,
            "cards played before B100 do not count"
        );
        p.played_cards = vec!["B100".into(), "C154".into(), "C156".into()];
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            2
        );
        p.played_cards = vec!["B100".into(), "A116".into()];
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            1,
            "A116's printed text qualifies"
        );
        p.played_cards.swap(0, 1);
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            0,
            "A116 was played too early"
        );
    }

    #[test]
    fn b100_a116_normal_play_order_scores_at_game_end_and_replays() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        let set = card_set_for_game(2, true);
        let mut hands = vec![vec!["B100".to_owned(), "A116".to_owned()], Vec::new()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut fillers = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !matches!(card.id.as_str(), "B100" | "A116"));
            for hand in &mut hands {
                let existing = if kind == CardKind::Occupation {
                    hand.len()
                } else {
                    0
                };
                hand.extend(
                    (&mut fillers)
                        .take(7 - existing)
                        .map(|card| card.id.clone()),
                );
            }
        }
        for (order, expected) in [(["B100", "A116"], 1), (["A116", "B100"], 0)] {
            let mut game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 2,
                    seed: 2400,
                    additional_action_space_enabled: false,
                },
                set.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            for round in 1..=14 {
                assert_eq!(game.public.round, round);
                assert_eq!(game.public.active_player, 0);
                let first = if let Some(&card_id) = order.get(usize::from(round - 1)) {
                    Action {
                        space: Space::Lessons,
                        detail: Detail::PlayOccupation {
                            card_id: card_id.into(),
                        },
                    }
                } else {
                    Action {
                        space: Space::Forest,
                        detail: Detail::None,
                    }
                };
                game.apply(first).unwrap();
                for space in [Space::ClayPit, Space::DayLaborer, Space::ReedBank] {
                    game.apply(Action {
                        space,
                        detail: Detail::None,
                    })
                    .unwrap();
                }
            }
            assert!(game.public.finished);
            assert_eq!(
                game.public.players[0].played_cards,
                order.map(str::to_owned)
            );
            let inputs = crate::score::scoring_inputs_for_game(&game).unwrap();
            let score = crate::score::score_with_cards(inputs[0], &game.card_set);
            assert_eq!(score.categories["card_bonus"], expected);
            let standings = crate::score::standings_for_game(&game).unwrap();
            assert_eq!(standings.scores[0].categories["card_bonus"], expected);
            let replay = Game::load_json(&game.save_json().unwrap()).unwrap();
            assert_eq!(replay.public, game.public);
            let inputs = crate::score::scoring_inputs_for_game(&replay).unwrap();
            let score = crate::score::score_with_cards(inputs[0], &replay.card_set);
            assert_eq!(score.categories["card_bonus"], expected);
            let standings = crate::score::standings_for_game(&replay).unwrap();
            assert_eq!(standings.scores[0].categories["card_bonus"], expected);
        }
    }

    #[test]
    fn c035_scores_minus_one_per_hand_card() {
        let set = CardSet {
            definitions: new_mechanism_card_definitions(2),
        };
        let mut p = Player::new(0, 0);
        p.played_cards = vec!["C035".into()];
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 4)),
            -4
        );
    }

    #[test]
    fn b030_and_c132_score_from_their_tracked_state() {
        let set = CardSet {
            definitions: new_mechanism_card_definitions(3),
        };
        let mut p = Player::new(0, 0);
        p.played_cards = vec!["B030".into()];
        p.perimeter_fence_wood_substitutions = 3;
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            3
        );
        let mut p = Player::new(0, 0);
        p.played_cards = vec!["C132".into()];
        p.house = House::Stone;
        p.farm[1].tile = Tile::Room;
        p.farm[1].wood_on_room = 1;
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            1,
            "one stone-house room with wood scores 1"
        );
        p.house = House::Clay;
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            0,
            "clay house scores nothing"
        );
    }

    #[test]
    fn perimeter_edge_geometry_covers_the_board_border() {
        // 3x5 board: 10 border segments (5 top + 5 bottom + 3 left + 3 right).
        assert_eq!(crate::model::perimeter_edges().len(), 16);
        assert!(crate::model::is_perimeter_edge((0, 1)));
        assert!(crate::model::is_perimeter_edge((18, 19)));
        assert!(crate::model::is_perimeter_edge((6, 12)));
        assert!(crate::model::is_perimeter_edge((11, 17)));
        // An interior edge (shared by cells 0 and 1) is not perimeter.
        assert!(!crate::model::is_perimeter_edge((1, 7)));
    }
    #[test]
    fn a088_fence_discount_three() {
        let mut p = Player::new(0, 0);
        activate("A088", &mut p);
        assert_eq!(p.free_fence_wood, 3);
    }
    #[test]
    fn b095_major_stone_discount() {
        let mut p = Player::new(0, 0);
        activate("B095", &mut p);
        assert!(p.major_stone_discount_by_rooms);
    }
    #[test]
    fn a025_bassinet_allows_first_occupied_non_accumulating() {
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        p.supply.reed = 1;
        activate("A025", &mut p);
        assert!(p.played_cards.contains(&"A025".to_string()));
    }
    #[test]
    fn a026_sleeping_corner_requires_two_grain_fields() {
        let set = CardSet {
            definitions: verified_passive_cards(),
        };
        let card = set.definition("A026").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 1);
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        // Without 2 grain fields, cannot play
        assert!(!can_play(&set, card, &p, 0, 0));
        // Add 2 grain fields
        p.farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        assert!(can_play(&set, card, &p, 0, 0));
    }
    #[test]
    fn a085_homekeeper_sets_flag() {
        let mut p = Player::new(0, 0);
        activate("A085", &mut p);
        assert!(p.has_homekeeper);
    }
    #[test]
    fn a087_conservator_sets_flag() {
        let mut p = Player::new(0, 0);
        activate("A087", &mut p);
        assert!(p.has_conservator);
    }
    #[test]
    fn b126_room_cost_three() {
        let mut p = Player::new(0, 0);
        activate("B126", &mut p);
        assert_eq!(p.room_material_cost, Some(3));
    }
    #[test]
    fn b050_limits_occupation_count() {
        let mut set = CardSet {
            definitions: verified_round_and_harvest_cards(),
        };
        for i in 0..4 {
            set.definitions.push(CardDefinition {
                use_limit: None,
                id: format!("occ{i}"),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
        }
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        assert!(can_play(&set, set.definition("B050").unwrap(), &p, 1, 0));
        p.played_cards.extend((0..4).map(|i| format!("occ{i}")));
        assert!(!can_play(&set, set.definition("B050").unwrap(), &p, 1, 0));
    }
}

/// Additional A/B occupations with unambiguous fixed, public-state effects.
pub fn verified_simple_occupations(players: usize) -> Vec<CardDefinition> {
    let mut result = vec![
        CardDefinition {
            use_limit: None,
            id: "A110".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterClayConstructionGain {
                good: Good::Food,
                amount: 3,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "B107".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::StartRoundGain {
                good: Good::Food,
                amount: 3,
                house: Some(House::Stone),
                rooms: None,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
    ];
    // B102 女性顧問 (Consultant): on play, gain the printed per-player-count
    // reward — 2 players 3 clay, 3 players 2 reed, 4 players 2 sheep. Each
    // variant is a plain unguarded effect; the registry merge
    // (`merge_card_variants` "B102") guards every variant behind paired
    // Minimum/MaximumPlayers prerequisites so exactly one series projects at
    // any given player count. Source: data/bga-card-specs/B102.json
    // (player_count_table 2=clay/3, 3=reed/2, 4=sheep/2).
    match players {
        2 => result.push(CardDefinition {
            use_limit: None,
            id: "B102".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayGain {
                good: Good::Clay,
                amount: 3,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }),
        3 => result.push(CardDefinition {
            use_limit: None,
            id: "B102".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayGain {
                good: Good::Reed,
                amount: 2,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }),
        4 => result.push(CardDefinition {
            use_limit: None,
            id: "B102".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayGainAnimal {
                animal: Animal::Sheep,
                amount: 2,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }),
        _ => {}
    }
    result
}

/// on_play build_stable chapter: bga-checked minor improvements (A001 雨除け
/// Shelter / C002 厩 Stable / E001 簡易納屋 Pole Barns) whose printed effects
/// map onto the typed effect vocabulary, sourced from the BGA Agricola card
/// wiki (agricola.cloudfree.jp; A001 p=3424, C002 p=3087, E001 p=2752,
/// cross-checked against the English list). All three are printed "pass
/// left"; this base does not model post-play destinations (the engine has no
/// `post_play` field yet — that lands with the ch02 pass-left chapter), so
/// the cards stay in the played area here, exactly like every other card on
/// this base.
///
/// These are deliberately kept OUT of `verified_basic_card_set` (same as the
/// band pools): the built-in A/B two-player preset must keep its pool size,
/// distribution digest and recorded replay hashes unchanged.
pub fn verified_build_stable_cards() -> Vec<CardDefinition> {
    let minor = CardKind::MinorImprovement;
    vec![
        crate::cards::per_card_generated::a001::card_definition(),
        // C002 厩 (Stable): cost 1 wood; on play build 1 free stable (the
        // stable itself is free, the card cost is still paid).
        CardDefinition {
            use_limit: None,
            id: "C002".to_owned(),
            kind: minor,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::OnPlayBuildStable {
                amount: 1,
                wood_cost: 0,
                scope: StablePlacementScope::AnySite,
            }],
            // Printed 「左隣に渡す」: passes to the left neighbor's hand.
            post_play: crate::cards::PostPlayDestination::LeftNeighborHand,
        },
        // E001 簡易納屋 (Pole Barns): cost 2 wood and requires 15 fence
        // segments; on play build up to 3 free stables (the printed "up to"
        // is the owner's choice; the deterministic engine builds as many as
        // legal sites allow, so fewer when the farm is nearly full).
        CardDefinition {
            use_limit: None,
            id: "E001".to_owned(),
            kind: minor,
            cost: vec![(Good::Wood, 2)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumFences(15),
                },
                CardEffect::OnPlayBuildStable {
                    amount: 3,
                    wood_cost: 0,
                    scope: StablePlacementScope::AnySite,
                },
            ],
            // Printed 「左隣に渡す」: passes to the left neighbor's hand.
            post_play: crate::cards::PostPlayDestination::LeftNeighborHand,
        },
    ]
}

#[cfg(test)]
mod simple_occupation_tests {
    use super::super::*;
    #[test]
    fn a110_triggers_once_for_clay_room_or_stone_renovation() {
        let set = CardSet {
            definitions: verified_simple_occupations(2),
        };
        let mut old = Player::new(0, 0);
        old.house = House::Clay;
        old.played_cards.push("A110".into());
        let mut built = old.clone();
        built.farm[1].tile = Tile::Room;
        after_clay_construction(&set, &old, &mut built).unwrap();
        assert_eq!(built.supply.food, 3);
        let mut stone = old.clone();
        stone.house = House::Stone;
        after_clay_construction(&set, &old, &mut stone).unwrap();
        assert_eq!(stone.supply.food, 3);
        let mut not_clay = old.clone();
        not_clay.house = House::Wood;
        let mut extra = not_clay.clone();
        extra.farm[1].tile = Tile::Room;
        after_clay_construction(&set, &not_clay, &mut extra).unwrap();
        assert_eq!(extra.supply.food, 0);
    }
    #[test]
    fn b107_starts_payments_only_once_in_stone_house() {
        let set = CardSet {
            definitions: verified_simple_occupations(2),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("B107".into());
        start_round_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 0);
        p.house = House::Stone;
        start_round_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 3);
    }
    #[test]
    fn b102_gains_three_clay_only_in_two_player_subset() {
        let set = CardSet {
            definitions: verified_simple_occupations(2),
        };
        let mut p = Player::new(0, 0);
        play(
            &set,
            &mut vec!["B102".into()],
            &mut p,
            "B102",
            CardKind::Occupation,
            1,
            0,
        )
        .unwrap();
        assert_eq!(p.supply.clay, 3);
        // The 3-player subset carries its own Reed 2 variant and the
        // 4-player subset the Sheep 2 OnPlayGainAnimal variant, so the
        // two-player clay variant is the only one that can fire here.
        let three = verified_simple_occupations(3);
        let b102_3 = three
            .iter()
            .find(|c| c.id == "B102")
            .expect("B102 3-player variant must exist");
        assert_eq!(
            b102_3.effects,
            vec![CardEffect::OnPlayGain {
                good: Good::Reed,
                amount: 2
            }]
        );
        let four = verified_simple_occupations(4);
        let b102_4 = four
            .iter()
            .find(|c| c.id == "B102")
            .expect("B102 4-player variant must exist");
        assert_eq!(
            b102_4.effects,
            vec![CardEffect::OnPlayGainAnimal {
                animal: Animal::Sheep,
                amount: 2
            }]
        );
        assert!(verified_simple_occupations(5)
            .iter()
            .all(|c| c.id != "B102"));
    }
    #[test]
    fn only_implemented_cards_are_in_two_player_preset() {
        let set = verified_basic_card_set(2).unwrap();
        // PR #385 review fix (e): A145 is 3+ players only (eligibility
        // "2": "no"), so the preset is 37 = 17 occupations + 20 minors.
        // After merge with main (PR #393 etc.), additional cards are included:
        // C141, A050, D061, C083, C147, A109, etc.
        let total = set.definitions.len();
        let occ = set
            .definitions
            .iter()
            .filter(|x| x.kind == CardKind::Occupation)
            .count();
        let minor = set
            .definitions
            .iter()
            .filter(|x| x.kind == CardKind::MinorImprovement)
            .count();
        // B114/A049/C067 (StartRoundGainIf* wave) join the two-player preset;
        // A157 stays out (4 players only), so the count is 41 + 3 = 44
        // (occupations 18 + 1, minors 23 + 2).
        // D054 マスの池 (spec eligibility "2": "yes") joins the preset as a
        // minor: 44 -> 45 total (occupations unchanged, minors 25 -> 26).
        // D026 大工の敷地 / E024 野心 add 2 more minors: 45 + 2 = 47 total
        // (occupations 19, minors 26 -> 28).
        // C013 Wood Slide Hammer (PR #487 merge) joins as a 2p-eligible minor:
        // 47 -> 48 total (occupations 19, minors 28 -> 29).
        // PR #452 (D081/B016/A037) joins as three more 2p-eligible minors:
        // 48 -> 51 total (occupations 19, minors 29 -> 32).
        // A025/A026 (minors) + A085/A087 (occupations) join via
        // verified_passive_cards (PR #472): 51 -> 55 total (occupations
        // 19 -> 21, minors 32 -> 34).
        // PR #671 (t_5d2f85c5): A040/B030/B038 (minors +3) + B100 (occupation +1):
        // 55 -> 59 total (occupations 21 -> 22, minors 34 -> 37).
        // #2161: remove 3+ C141 from this 2p preset.
        assert_eq!(total, 58);
        assert_eq!(occ, 21);
        assert_eq!(minor, 37);
        assert!(verified_basic_card_set(3).is_err());
    }
}

pub fn verified_extra_simple_cards() -> Vec<CardDefinition> {
    vec![
        CardDefinition {
            use_limit: None,
            id: "B010".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 3), (Good::Food, 3)],
            points: 0,
            effects: vec![CardEffect::Passive {
                rule: PassiveRule::HousingSpace(1),
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "A063".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 2), (Good::Stone, 2)],
            points: 2,
            effects: vec![CardEffect::AfterHarvestBakeGain { amount: 3 }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D026 大工の敷地 (Carpenter's Yard): cost 1 wood + 1 reed, 1 VP.
        // Passive: when taking a Minor Improvement action (MeetingPlace), may build Joinery or Well.
        CardDefinition {
            use_limit: None,
            id: "D026".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1), (Good::Reed, 1)],
            points: 1,
            effects: vec![CardEffect::Passive {
                rule: PassiveRule::AllowMajorViaMinor {
                    joinery_and_well_only: true,
                },
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E024 野心 (Ambition): prerequisite 2 occupations, 0 VP.
        // Passive: when taking a Minor Improvement action (MeetingPlace), may build any major improvement.
        CardDefinition {
            use_limit: None,
            id: "E024".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::Passive {
                    rule: PassiveRule::AllowMajorViaMinor {
                        joinery_and_well_only: false,
                    },
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
    ]
}

/// Chapter 1 round-start cards (A090/A151/A152/B097/B106/B135/C064) mapped from
/// bga_checked specifications. These use the new StartRoundGain vocabulary
/// and custom StartRound* effect variants for complex triggers.
pub fn verified_round_start_cards() -> Vec<CardDefinition> {
    let minor = CardKind::MinorImprovement;
    let occupation = CardKind::Occupation;
    vec![
        // A090 鋤職人 (Plow Driver): at each round start, if the owner lives in a
        // stone house, may pay 1 food to plow exactly 1 field. Optional.
        CardDefinition {
            use_limit: None,
            id: "A090".into(),
            kind: occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::StartRoundPlowFieldIfHouse {
                house: House::Stone,
                food_cost: 1,
                fields: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A151 吟遊楽人 (Minstrel): at each round start in rounds 1-4, if the round
        // action space for that round is unused (no worker placed), copy its
        // effect. The copied effect is resolved deterministically without placing
        // a worker. Not optional (automatic when condition met). 4 players only.
        // A151 also has returning-home phase copy effect
        CardDefinition {
            use_limit: None,
            id: "A151".into(),
            kind: occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::StartRoundCopyUnusedRoundSpace { max_round: 4 },
                CardEffect::ReturningHomeCopyEffect { max_round: 4 },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A152 夜学生: during returning home, if nobody returned from Lessons,
        // its owner may pay 1 food to play an occupation. Four players only.
        CardDefinition {
            use_limit: None,
            id: "A152".into(),
            kind: occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::ReturningHomePlayOccupationIfLessonsEmpty { food_cost: 1 },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B097 学者 (Scholar): at each round start, if the owner has a stone house,
        // may either pay 1 food to play an occupation from hand, or pay the normal
        // cost to play a minor improvement from hand. Optional. All player counts.
        CardDefinition {
            use_limit: None,
            id: "B097".into(),
            kind: occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::StartRoundPlayCardIfStoneHouse {
                occupation_food_cost: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B106 清廉潔白な人 (Moral Crusader): at each round start, if there are any
        // goods on revealed round action spaces (accumulations), gain 1 food.
        // Unconditional gain when condition met. All player counts.
        CardDefinition {
            use_limit: None,
            id: "B106".into(),
            kind: occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::StartRoundGainIfGoodsOnRoundSpaces {
                good: Good::Food,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B135 栄養士 (Nutrition Expert): at each round start, may exchange 1 animal
        // of any owned type, 1 grain, and 1 vegetable for 5 food and 2 points.
        // Optional. 3+ players only.
        CardDefinition {
            use_limit: None,
            id: "B135".into(),
            kind: occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::StartRoundExchangeForFoodAndPoints {
                    give_animal: true,
                    give_grain: 1,
                    give_vegetable: 1,
                    receive_food: 5,
                    receive_points: 2,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C064 穀物蒸留酒製造所 (Corn Schnapps Distillery): cost 1 wood + 2 clay,
        // 1 printed point. At each round start, may pay 1 grain to place 1 food
        // on each of the next 4 round action spaces. Optional. All player counts.
        // The payment is a player decision consumed from the round-start plan
        // channel (Player::round_start_plans); the paid food is delivered by
        // the shared StartRoundCollectOwnRoundSpace half (C047/C166 pattern).
        CardDefinition {
            use_limit: None,
            id: "C064".into(),
            kind: minor,
            cost: vec![(Good::Wood, 1), (Good::Clay, 2)],
            points: 1,
            effects: vec![
                CardEffect::StartRoundPlaceFoodOnNextRoundSpaces {
                    grain_cost: 1,
                    food_per_space: 1,
                    num_spaces: 4,
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
    ]
}

/// Chapter 2 round-start / preparation-phase / work-phase-start cards
/// (A076 わら粘土, A096 受注生産職人, B070 新規購入, B089 馬手,
/// B110 路面舗装工, B116 岸辺の林業者, C103 青果商, E102 獲得者).
///
/// Kept as its own function (not folded into `verified_round_start_cards`)
/// because the chapter-1 function's exact card list is pinned by
/// `tests/ch06_round_start_gains.rs`. Like the band pools, these cards are
/// registered in the default registry but stay out of the A/B two-player
/// preset.
pub fn verified_round_start_phase_cards() -> Vec<CardDefinition> {
    let minor = CardKind::MinorImprovement;
    let occupation = CardKind::Occupation;
    vec![
        // A076 わら粘土 (Cob): at the start of each work phase, while the
        // owner's stock holds at least 1 clay, exchange exactly 1 grain for
        // 2 clay + 1 food. Optional; the work-phase-start dispatch has no
        // player-decision channel, so the engine exchanges deterministically
        // when the exchange is possible (see
        // card_events::handle_work_phase_start_optional_exchange).
        // Spec: data/bga-card-specs/A076.json (trigger work_phase_start).
        CardDefinition {
            use_limit: None,
            id: "A076".into(),
            kind: minor,
            cost: vec![(Good::Food, 1)],
            points: 0,
            effects: vec![CardEffect::WorkPhaseStartOptionalExchange {
                give: Good::Grain,
                give_amount: 1,
                receive: vec![(Good::Clay, 2), (Good::Food, 1)],
                require_good: Good::Clay,
                require_amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A096 受注生産職人 (Task Artisan): when played, gain 1 wood and one
        // Minor Improvement action; and each time a NEW stone accumulation
        // space (Western/Eastern Quarry round card) appears in a preparation
        // phase, repeat both. Each gain is followed by a minor-only
        // reservation in the play or round dispatcher.
        CardDefinition {
            use_limit: None,
            id: "A096".into(),
            kind: occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGain {
                    good: Good::Wood,
                    amount: 1,
                },
                CardEffect::StartRoundGainIfStoneSpaceRevealed {
                    good: Good::Wood,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B070 新規購入 (New Purchase): before each round that ends with a
        // harvest starts, buy up to 1 of each crop kind: 2 food -> 1 grain,
        // 4 food -> 1 vegetable. Spec: data/bga-card-specs/B070.json
        // (trigger harvest_start, offers with max_per_type 1). The card stays
        // in its owner's played area (spec post_play.destination =
        // "played_area"; the pass-left move belongs only to cards 001-009).
        CardDefinition {
            use_limit: None,
            id: "B070".into(),
            kind: minor,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::StartRoundBuyCropsIfHarvestRound {
                offers: vec![
                    StartRoundPurchaseOffer {
                        cost_food: 2,
                        gain_good: Good::Grain,
                        gain_amount: 1,
                    },
                    StartRoundPurchaseOffer {
                        cost_food: 4,
                        gain_good: Good::Vegetable,
                        gain_amount: 1,
                    },
                ],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B089 馬手 (Groom): when played, immediately gain 1 wood; once the
        // owner lives in a stone house, at the start of each round they may
        // build exactly 1 stable for 1 wood. Spec:
        // data/bga-card-specs/B089.json (trigger on_play plus the stone-house
        // round half).
        CardDefinition {
            use_limit: None,
            id: "B089".into(),
            kind: occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGain {
                    good: Good::Wood,
                    amount: 1,
                },
                CardEffect::StartRoundBuildStableIfStoneHouse { wood_cost: 1 },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B110 路面舗装工 (Pavior): each preparation-phase end with 1+ stone in
        // stock gains 1 food (round 14: 1 vegetable instead). Spec:
        // data/bga-card-specs/B110.json (trigger setup_phase_end).
        CardDefinition {
            use_limit: None,
            id: "B110".into(),
            kind: occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::StartRoundGainIfStoneStock {
                good: Good::Food,
                amount: 1,
                round14_good: Good::Vegetable,
                round14_amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B116 岸辺の林業者 (Shoreforester): when played, gain 1 wood; and each
        // time the empty Reed Bank accumulation space receives its reeds in
        // the preparation phase, gain 1 wood. Spec:
        // data/bga-card-specs/B116.json.
        CardDefinition {
            use_limit: None,
            id: "B116".into(),
            kind: occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGain {
                    good: Good::Wood,
                    amount: 1,
                },
                CardEffect::StartRoundGainIfReedBedReceivedReed {
                    good: Good::Wood,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C103 青果商 (Green Grocer): at the start of each round, exactly one
        // of the printed exchanges: 2 food <-> 1 grain (both directions),
        // cattle <-> vegetable and 2 sheep <-> vegetable (both directions).
        // The animal-side options are carried in the definition for catalog
        // fidelity but the engine can only resolve the goods-side ones: the
        // round-start channel cannot carry the animal placement plan the
        // printed animal exchanges need, so an animal option is skipped by
        // the handler (recorded limitation) instead of being guessed. The
        // goods-side options are resolved with the first-affordable policy.
        // Spec: data/bga-card-specs/C103.json.
        CardDefinition {
            use_limit: None,
            id: "C103".into(),
            kind: occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::StartRoundChooseExchange {
                options: vec![
                    StartRoundExchangeOption {
                        give: vec![(Good::Food, 2)],
                        give_animals: vec![],
                        receive: vec![(Good::Grain, 1)],
                        receive_animals: vec![],
                    },
                    StartRoundExchangeOption {
                        give: vec![(Good::Grain, 1)],
                        give_animals: vec![],
                        receive: vec![(Good::Food, 2)],
                        receive_animals: vec![],
                    },
                    StartRoundExchangeOption {
                        give: vec![],
                        give_animals: vec![(Animal::Cattle, 1)],
                        receive: vec![(Good::Vegetable, 1)],
                        receive_animals: vec![],
                    },
                    StartRoundExchangeOption {
                        give: vec![(Good::Vegetable, 1)],
                        give_animals: vec![],
                        receive: vec![],
                        receive_animals: vec![(Animal::Cattle, 1)],
                    },
                    StartRoundExchangeOption {
                        give: vec![],
                        give_animals: vec![(Animal::Sheep, 2)],
                        receive: vec![(Good::Vegetable, 1)],
                        receive_animals: vec![],
                    },
                    StartRoundExchangeOption {
                        give: vec![(Good::Vegetable, 1)],
                        give_animals: vec![],
                        receive: vec![],
                        receive_animals: vec![(Animal::Sheep, 2)],
                    },
                ],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E102 獲得者 (Acquirer): at the start of each round, pay food equal
        // to the family size to buy 1 good of choice from the general supply.
        // PR #490's fix is honored: an unaffordable payment spends nothing.
        // The printed animal options (sheep/boar/cattle) need an animal
        // placement plan this dispatch cannot carry, so the engine's option
        // list holds the six material/crop goods and the animal half is a
        // recorded limitation. Spec: data/bga-card-specs/E102.json.
        CardDefinition {
            use_limit: None,
            id: "E102".into(),
            kind: occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::StartRoundBuyGoodForFamilyFood {
                options: vec![
                    Good::Wood,
                    Good::Clay,
                    Good::Reed,
                    Good::Stone,
                    Good::Grain,
                    Good::Vegetable,
                ],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
    ]
}

pub fn verified_multiplayer_passive_cards(players: usize) -> Vec<CardDefinition> {
    if players < 3 {
        return vec![];
    }
    vec![
        CardDefinition {
            use_limit: None,
            id: "A143".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::Passive {
                    rule: PassiveRule::StoneDiscount(1),
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C129 二人目の配偶者 (Second Spouse): occupation, cost 0, 0 points, 3+
        // players. Ongoing: may use the Urgent Wish for Children space
        // (FamilyGrowthNoRoom, rounds 12-13) even when occupied by exactly one
        // other player's first person of the round, provided the owner has no
        // person there. Implemented as PassiveRule::SecondSpouseUrgentWishForChildren
        // consulted by engine `passive_shared_space_allowed`.
        CardDefinition {
            use_limit: None,
            id: "C129".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::Passive {
                    rule: PassiveRule::SecondSpouseUrgentWishForChildren,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
    ]
}
#[cfg(test)]
mod m6_extra_passive_tests {
    use super::super::*;
    #[test]
    fn b010_adds_housing_without_extra_tile() {
        let set = CardSet {
            definitions: verified_extra_simple_cards(),
        };
        let mut p = Player::new(0, 0);
        p.supply.wood = 3;
        p.supply.food = 3;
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
        assert_eq!(p.extra_housing, 1);
        assert_eq!(p.rooms(), 2);
    }
    #[test]
    fn a143_only_three_plus_and_reduces_stone() {
        assert!(verified_multiplayer_passive_cards(2).is_empty());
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
        assert_eq!(p.stone_cost_discount, 1);
    }
}

/// On-play exchange cards (A036 ファサード彫刻 / D009 獲物の交換) — implemented but not in the 2-player
/// verified preset per task constraints (verified_basic_card_set / MCTS digest unchanged).
///
/// A036's canonical definition lives in `src/cards/per_card/A036.rs` (Issue
/// #2792) and D009's in `src/cards/per_card/d009.rs` (Issue #2798): build.rs
/// auto-collects them into `all_per_card_definitions()`, so this pool reuses
/// those definitions instead of keeping second literals — a second `id:`
/// literal is a duplicate definition site that fails
/// `scripts/audit_card_reachability.py --check`.
/// Protected `tests/` (ch06_onplay_exchange, card_scenarios,
/// pasture_animal_return) build their exchange dispatcher sets from this
/// function, so it keeps carrying the A036 definition it historically owned.
/// The pool is never included in build_default_registry() (spec review.notes);
/// the exact-id filters keep the other A-deck per-card definitions (A099/A071)
/// out of this pool.
pub fn verified_exchange_cards() -> Vec<CardDefinition> {
    let mut cards = Vec::new();
    // A036 ファサード彫刻 (Facades Carving): on play, optionally exchange food for points,
    // capped at the number of completed harvests. Cost: 2 clay. Single source
    // of truth: the canonical definition in src/cards/per_card/A036.rs
    // (auto-collected by build.rs); the cap stays None there and the handler
    // derives it from DispatchContext.round + model::HARVEST_ROUNDS.
    cards.extend(
        crate::cards::all_per_card_definitions()
            .into_iter()
            .filter(|card| card.id == "A036"),
    );
    // D009 獲物の交換 (Game Trade): on play, exchange 2 sheep for 1 boar + 1 cattle.
    // Prerequisite: 2 sheep (cost is animal, not good).
    cards.extend(
        crate::cards::all_per_card_definitions()
            .into_iter()
            .filter(|card| card.id == "D009"),
    );
    cards
}

#[cfg(test)]
mod verified_exchange_card_tests {
    use super::super::*;

    fn play_card(id: &str, player: &mut Player) -> Result<(), String> {
        let set = CardSet {
            definitions: verified_exchange_cards(),
        };
        let mut hand = vec![id.to_string()];
        let kind = set.definition(id).unwrap().kind;
        play(&set, &mut hand, player, id, kind, 0, 0)
    }

    /// The LEGACY `cards::play` projection resolves exactly ONE exchange unit
    /// for one food → one point. The name says what this test really pins: the
    /// completed-harvest cap and the variable exchange amount are NOT visible
    /// here (this path cannot see the dispatch round), so they stay covered by
    /// the production dispatcher contract tests in
    /// `tests/ch06_onplay_exchange.rs` (A036-capped at round 8, A036-normal at
    /// round 14, round 2 cap 0 — Round 1 review P1-2).
    #[test]
    fn a036_legacy_projection_exchanges_one_food_for_one_point() {
        let mut player = Player::new(0, 0);
        player.supply.clay = 2; // cost
        player.supply.food = 5;
        play_card("A036", &mut player).unwrap();
        // Cost: 2 clay
        assert_eq!(player.supply.clay, 0);
        // Legacy projection: this hand-less path resolves exactly ONE exchange
        // unit and cannot see the dispatch round, so neither the variable
        // amount nor the dynamic completed-harvest cap applies here. The real
        // amounts (round 14 -> 5, round 8 -> 2, round 2 -> 0) are pinned on
        // the production dispatcher path in tests/ch06_onplay_exchange.rs
        // (Round 1 review P1-2).
        assert_eq!(player.supply.food, 4, "food_delta -1 (legacy: one unit)");
        assert_eq!(player.card_points, 1, "points_delta +1 (legacy: one unit)");
        assert_eq!(player.played_cards, vec!["A036"]);
    }

    #[test]
    fn a036_cannot_play_without_clay() {
        let mut player = Player::new(0, 0);
        player.supply.food = 5;
        let old = player.clone();
        assert!(play_card("A036", &mut player).is_err());
        assert_eq!(player, old);
    }

    // The D009 tests moved to src/cards/per_card/d009.rs (Issue #2798).

    /// Task constraint: the exchange cards live in their own pool and stay OUT
    /// of `verified_basic_card_set` (the 2-player preset), so the preset card
    /// count and the MCTS content-hash digest are unchanged by this PR.
    /// D009's own preset-exclusion assert lives in its per-card file.
    #[test]
    fn exchange_cards_are_absent_from_the_two_player_preset() {
        let preset = verified_basic_card_set(2).unwrap();
        assert!(preset.definition("A036").is_none());
        assert!(verified_basic_card_set(3).is_err());
    }

    /// `verified_exchange_cards` sources its A036 from the canonical
    /// `src/cards/per_card/A036.rs` definition (Issue #2792) — there is no
    /// second literal (scripts/audit_card_reachability.py --check fails on
    /// duplicate definition sites). This pin guards the protected-`tests/`
    /// contract: the sets those tests build from this function keep carrying
    /// the same A036 definition the per-card collector registers. Like D009
    /// (Issue #2798) the band-A chain excludes A036 by exact id, so the card
    /// stays out of the default registry and the deal pools (its registration
    /// pins live in the per-card file).
    #[test]
    fn a036_preset_mirror_matches_the_per_card_definition() {
        let mirror = verified_exchange_cards()
            .into_iter()
            .find(|card| card.id == "A036")
            .expect("A036 mirror in verified_exchange_cards");
        let per_card = crate::cards::all_per_card_definitions()
            .into_iter()
            .find(|card| card.id == "A036")
            .expect("A036 per_card definition is auto-collected by build.rs");
        assert_eq!(mirror, per_card);
    }
}

/// A036 ファサード彫刻 (Facades Carving) のシナリオテスト。
///
/// 印刷本文（正: `data/bga-card-specs/A036.json` と台帳 `card_text`）は
/// 「このカードを出したとき、食料を好きなだけ1つにつきボーナス1点に交換できる。
/// ただし最大で終わっている収穫の数まで」。コストは粘土2（`docs/rule-decisions.md`
/// の2026-12-04人間決定・BGA優先）、前提なし（spec `play.prerequisites: []`）、
/// 印刷点0、`played_area` 残留。本モジュールは本番 `card_events::dispatch_play`
/// 経路で、発動条件の成立/不成立、完了収穫数という対象範囲の境界、対象がオーナー
/// だけであること、コスト（粘土2）の支払い、収穫ラウンドをまたぐタイミングの
/// 前後を確認する。レガシー投影の `verified_exchange_card_tests` と契約テスト
/// `tests/ch06_onplay_exchange.rs`（保護パス）が担保する基本ケースとは、
/// 本モジュールが足す境界（食料=上限・上限+1・ラウンド4/5の収穫境界・
/// 粘土1で1枚不足・隣人不変）で重複しない。
#[cfg(test)]
mod a036_facades_carving_scenario_tests {
    use super::super::*;
    use super::verified_exchange_cards;
    use crate::card_events::dispatch_play;
    use std::collections::{BTreeMap, BTreeSet};

    fn a036_set() -> CardSet {
        CardSet {
            definitions: verified_exchange_cards(),
        }
    }

    fn a036_card() -> CardDefinition {
        let set = a036_set();
        set.definition("A036").expect("A036 in pool").clone()
    }

    /// 本番ディスパッチ経路。生産では `pay_for_card_play` がコストを払ってから
    /// カードをプレイエリアへ移し `dispatch_play` を呼ぶため、その順序を再現する
    /// （`tests/ch06_onplay_exchange.rs` と同型のハーネス）。
    fn dispatch_a036(
        owner: &Player,
        neighbor: &Player,
        round: u8,
    ) -> (Vec<Player>, Vec<Vec<String>>) {
        let set = a036_set();
        let card = set.definition("A036").expect("A036 in pool");
        let mut owner = owner.clone();
        for &(good, amount) in &card.cost {
            owner
                .supply
                .pay(good, amount)
                .expect("clay cost is affordable");
        }
        let mut cards = CardState {
            discarded: Default::default(),
            hands: vec![vec![], vec![]],
            ..Default::default()
        };
        let mut players = vec![owner, neighbor.clone()];
        players[0].played_cards.push("A036".to_owned());
        let mut market = Vec::new();
        let mut well = BTreeMap::new();
        let mut budget = 64u32;
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut pending = None;
        dispatch_play(
            &set,
            0,
            "A036",
            0,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            round,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            true,
        )
        .expect("A036 dispatch must succeed");
        assert!(
            pending.is_none(),
            "A036 resolves its exchange inside dispatch"
        );
        (players, cards.hands)
    }

    /// 定義が印刷本文どおりか: 種別・コスト粘土2・印刷点0・前提なし・
    /// 単一のon_play任意交換（食料→点、上限はプレイ時点の完了収穫から動的）・
    /// `played_area` 残留。
    #[test]
    fn a036_definition_matches_the_printed_card() {
        let card = a036_card();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Clay, 2)], "printed cost is 2 clay");
        assert_eq!(card.points, 0, "printed points are 0");
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        let has_prerequisite = card
            .effects
            .iter()
            .any(|effect| matches!(effect, CardEffect::Prerequisite { .. }));
        assert!(!has_prerequisite, "the card states no prerequisite");
        assert_eq!(card.effects.len(), 1, "one on-play exchange effect");
        match card.effects.first() {
            Some(CardEffect::OnPlayExchange {
                give,
                receive,
                give_is_cost,
                optional,
                cap,
            }) => {
                assert_eq!(give.as_slice(), &[ExchangeResource::Good(Good::Food)]);
                assert_eq!(receive.as_slice(), &[ExchangeResource::Points]);
                assert!(!*give_is_cost, "food is exchanged, not prepaid");
                assert!(*optional, "the exchange is optional");
                assert!(cap.is_none(), "cap derives from completed harvests");
            }
            other => panic!("unexpected effect: {other:?}"),
        }
    }

    /// 発動条件を満たす場合: 完了収穫が残っていれば食料を上限まで交換する。
    /// ラウンド11の完了収穫は {4, 7, 9} = 3。食料5から3を交換し、
    /// 粘土はコスト（5→3）だけが減る — 交換は粘土に触れない。
    #[test]
    fn a036_exchanges_food_for_points_when_completed_harvests_remain() {
        let mut owner = Player::new(0, 0);
        owner.supply.clay = 5;
        owner.supply.food = 5;
        let neighbor = Player::new(1, 0);
        let (players, _hands) = dispatch_a036(&owner, &neighbor, 11);
        assert_eq!(players[0].supply.clay, 3, "clay cost 2 paid exactly once");
        assert_eq!(players[0].supply.food, 2, "3 food exchanged for points");
        assert_eq!(players[0].bonus_points, 3, "points land at play time");
        assert_eq!(players[0].played_cards, vec!["A036".to_owned()]);
    }

    /// 発動条件を満たさない場合（上限0）: ラウンド4は収穫前なので
    /// 「終わっている収穫」が0。食料があっても交換は発動しないが、
    /// プレイとコスト支払いは成功する。
    #[test]
    fn a036_exchanges_nothing_before_the_first_harvest_completes() {
        let mut owner = Player::new(0, 0);
        owner.supply.clay = 2;
        owner.supply.food = 3;
        let neighbor = Player::new(1, 0);
        let (players, _hands) = dispatch_a036(&owner, &neighbor, 4);
        assert_eq!(players[0].supply.clay, 0, "cost is paid even at cap 0");
        assert_eq!(players[0].supply.food, 3, "cap 0: nothing exchanged");
        assert_eq!(players[0].bonus_points, 0, "no points before the harvest");
        assert_eq!(players[0].played_cards, vec!["A036".to_owned()]);
    }

    /// タイミング（後）: ラウンド4の収穫が終わるとラウンド5から上限1。
    /// 同じ食料3でも交換が1だけ開く — 上限は「終わっている収穫」の数。
    #[test]
    fn a036_counts_the_round4_harvest_from_round5_onward() {
        let mut owner = Player::new(0, 0);
        owner.supply.clay = 2;
        owner.supply.food = 3;
        let neighbor = Player::new(1, 0);
        let (players, _hands) = dispatch_a036(&owner, &neighbor, 5);
        assert_eq!(players[0].supply.clay, 0, "cost paid");
        assert_eq!(players[0].supply.food, 2, "one unit after round 4");
        assert_eq!(players[0].bonus_points, 1, "one harvest, one point");
    }

    /// 対象範囲の境界: 食料 = 完了収穫数なら全量が交換され、食料は残らない
    /// （上限は境界を含む）。ラウンド9の完了収穫は {4, 7} = 2。
    #[test]
    fn a036_boundary_food_equal_to_cap_exchanges_everything() {
        let mut owner = Player::new(0, 0);
        owner.supply.clay = 2;
        owner.supply.food = 2;
        let neighbor = Player::new(1, 0);
        let (players, _hands) = dispatch_a036(&owner, &neighbor, 9);
        assert_eq!(players[0].supply.food, 0, "food == cap exchanges all");
        assert_eq!(players[0].bonus_points, 2, "two harvests, two points");
    }

    /// 対象範囲の境界: 食料が上限を1つだけ超えると1食料が残る。
    /// ラウンド13の完了収穫は {4, 7, 9, 11} = 4。
    #[test]
    fn a036_boundary_one_food_above_cap_keeps_the_remainder() {
        let mut owner = Player::new(0, 0);
        owner.supply.clay = 2;
        owner.supply.food = 5;
        let neighbor = Player::new(1, 0);
        let (players, _hands) = dispatch_a036(&owner, &neighbor, 13);
        assert_eq!(players[0].supply.food, 1, "one food above the cap stays");
        assert_eq!(players[0].bonus_points, 4, "exactly four harvests");
    }

    /// 発動条件を満たさない場合（支払い資源なし）: 交換する食料が無ければ
    /// 上限が5残っていても交換は発動せず、プレイは成功する。
    #[test]
    fn a036_declines_the_exchange_without_food() {
        let mut owner = Player::new(0, 0);
        owner.supply.clay = 2;
        owner.supply.food = 0;
        let neighbor = Player::new(1, 0);
        let (players, _hands) = dispatch_a036(&owner, &neighbor, 14);
        assert_eq!(players[0].supply.food, 0, "nothing to exchange");
        assert_eq!(players[0].bonus_points, 0, "declined exchange grants 0");
        assert_eq!(players[0].played_cards, vec!["A036".to_owned()]);
    }

    /// 対象範囲: 交換はオーナーの食料と得点だけを変え、隣人は一切触られない。
    #[test]
    fn a036_only_the_owner_pays_food_and_gains_points() {
        let mut owner = Player::new(0, 0);
        owner.supply.clay = 2;
        owner.supply.food = 3;
        let mut neighbor = Player::new(1, 0);
        neighbor.supply.food = 4;
        let (players, hands) = dispatch_a036(&owner, &neighbor, 8);
        assert_eq!(players[0].supply.food, 1, "owner exchanges 2 of 3 food");
        assert_eq!(players[0].bonus_points, 2, "owner gains the points");
        assert_eq!(players[1].supply.food, 4, "neighbour food untouched");
        assert_eq!(players[1].bonus_points, 0, "neighbour gains nothing");
        assert!(
            players[1].played_cards.is_empty(),
            "neighbour plays nothing"
        );
        assert!(
            hands.iter().all(|hand| hand.is_empty()),
            "A036 passes to nobody"
        );
    }

    /// コストの支払い: 粘土1では出せず、拒否されたプレイは何も支払わず、
    /// 手札も変化しない（ちょうど粘土2で出せる境界は既存の
    /// `a036_legacy_projection_exchanges_one_food_for_one_point`）。
    #[test]
    fn a036_play_is_rejected_one_clay_short() {
        let set = a036_set();
        let card = a036_card();
        let mut player = Player::new(0, 0);
        player.supply.clay = 1;
        player.supply.food = 3;
        let mut hand = vec!["A036".to_owned()];
        let before = player.clone();
        assert!(!can_play(&set, &card, &player, 1, 0), "one clay is short");
        let kind = CardKind::MinorImprovement;
        let rejected = play(&set, &mut hand, &mut player, "A036", kind, 1, 0);
        assert!(rejected.is_err(), "the play must be rejected");
        assert_eq!(player, before, "a rejected play pays nothing");
        assert_eq!(hand, vec!["A036".to_owned()], "the hand is unchanged");
    }
}
