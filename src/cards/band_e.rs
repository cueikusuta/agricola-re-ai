//! E-deck band card definitions.
use super::{
    AccumulationCountMode, AccumulationMatcher, CardDefinition, CardEffect, CardKind,
    CardRequirement, HarvestFieldRule, ScoreBonusRule,
};
use crate::model::{Crop, Good, Space};

/// E-deck band 070-120 cards whose printed effects are fully expressible with
/// the current typed effect vocabulary (BGA Agricola card wiki;
/// E117 p=2636). Kept out of the A/B two-player preset, same as
/// [`verified_band_c_cards`] and [`verified_band_d_cards`].
pub fn verified_band_e_cards() -> Vec<CardDefinition> {
    let gain = |space: Space, good: Good, amount: u32| CardEffect::AfterWorkerGain {
        space,
        good,
        amount,
    };
    vec![
        CardDefinition {
            use_limit: None,
            id: "E117".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::HarvestFieldGain {
                rule: HarvestFieldRule::HasWheatField,
                good: Good::Wood,
                amount: 2,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E107 土地調査士 (Land Surveyor): at the field phase, 2/4/6/7 or
        // more plowed fields yield 1/2/3/4 food
        // (agricola.cloudfree.jp ?p=2646).
        CardDefinition {
            use_limit: None,
            id: "E107".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::HarvestFieldGain {
                rule: HarvestFieldRule::FieldCountThresholds {
                    thresholds: [2, 4, 6, 7],
                    amounts: [1, 2, 3, 4],
                },
                good: Good::Food,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E111 世捨て人 (Recluse): with no minor improvements played, 1 food
        // at each round start and 1 wood at the start of each harvest
        // (agricola.cloudfree.jp ?p=2642).
        CardDefinition {
            use_limit: None,
            id: "E111".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::StartRoundGainIfNoMinorPlayed {
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::HarvestFieldGainIfNoMinorPlayed {
                    good: Good::Wood,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E113 教母 (Godmother): 1 vegetable per family-growth action (the
        // engine's family-growth spaces: with room, without room, and the
        // modest 2p variant) (agricola.cloudfree.jp ?p=2640).
        CardDefinition {
            use_limit: None,
            id: "E113".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                gain(Space::FamilyGrowthWithRoom, Good::Vegetable, 1),
                gain(Space::FamilyGrowthNoRoom, Good::Vegetable, 1),
                gain(Space::ModestFamilyGrowth, Good::Vegetable, 1),
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E118 薪切り (Kindling Gatherer): 1 extra wood per food gain from an
        // action space; the BGA wiki lists 日雇い/漁/小劇場/資材市場 as the
        // trigger spaces (agricola.cloudfree.jp ?p=2635), same printed list
        // style as A155.
        CardDefinition {
            use_limit: None,
            id: "E118".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                gain(Space::DayLaborer, Good::Wood, 1),
                gain(Space::Fishing, Good::Wood, 1),
                gain(Space::TravelingPlayers, Good::Wood, 1),
                gain(Space::ResourceMarket, Good::Wood, 1),
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E034 登記簿 (Land Register): cost 1 wood; at scoring, +2 points if
        // every farmyard space is used.
        CardDefinition {
            use_limit: None,
            id: "E034".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::FarmyardAllUsed,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E035 人間不信 (Misanthropy): cost 1 wood; at scoring, 2/3/5 points for
        // exactly 4/3/2 family members.
        CardDefinition {
            use_limit: None,
            id: "E035".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::ExactFamilyMembers,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E006 再集計 (Recount): cost 0; on play, for each of wood/clay/
        // reed/stone the owner already holds at least 4 of, gain 1 of that
        // good, then pass the card to the left neighbor's hand
        // (PostPlayPassLeft). The card does not remain in the owner's
        // played_cards. Spec eligibility 2/3/4 = unknown, so no
        // MinimumPlayers prerequisite is expressed here.
        CardDefinition {
            use_limit: None,
            id: "E006".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGainEachWithAtLeast {
                    goods: vec![Good::Wood, Good::Clay, Good::Reed, Good::Stone],
                    threshold: 4,
                    amount: 1,
                },
                CardEffect::PostPlayPassLeft,
            ],
            // Destination is expressed by the `PostPlayPassLeft` effect (main's
            // engine-level `handle_post_play_destination`), not the
            // `post_play` field, so it stays at the default PlayedArea here.
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E032 身廊 (Nave): cost 2 stone + 1 reed; at scoring, 1 point per
        // farmyard column (of the 5) holding at least one room
        // (agricola.cloudfree.jp ?p=2721).
        CardDefinition {
            use_limit: None,
            id: "E032".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Stone, 2), (Good::Reed, 1)],
            points: 0,
            effects: vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::ColumnsWithRoom,
            }],
            // post_play is left at PlayedArea: this card prints no pass-left
            // effect (scoring-only card).
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E050 野草 (Wild Greens): each time you sow, gain 1 food per distinct
        // crop type sown in that action. Minor improvement, 0 points.
        CardDefinition {
            use_limit: None,
            id: "E050".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterSowGainPerDistinctCrop { amount: 1 }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E055 石の堰 (Stone Weir): cost 1 stone, 1 bonus point, prerequisites
        // 2 occupations. Each time the owner uses the Fishing accumulation
        // space with 0/1/2/3 food standing on it, gain an additional 4/3/2/1
        // food from the general supply (BGA wiki E055 p=2698 and the English
        // list). The pre-placement count is the amount standing, because the
        // Fishing space pays out what it holds.
        CardDefinition {
            use_limit: None,
            id: "E055".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Stone, 1)],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::AfterWorkerAccumulationCountGain {
                    matcher: AccumulationMatcher::Space(Space::Fishing),
                    mode: AccumulationCountMode::Exact,
                    tiers: vec![
                        (0, vec![(Good::Food, 4)]),
                        (1, vec![(Good::Food, 3)]),
                        (2, vec![(Good::Food, 2)]),
                        (3, vec![(Good::Food, 1)]),
                    ],
                    bonus_same_good: 0,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E059 刃付き櫛 (Comb and Cutter): cost 1 wood, 0 points. Each time the
        // owner uses the Day Laborer action space, gain 1 food per sheep
        // standing on the Sheep Market accumulation space, up to 4 (BGA wiki
        // E059 p=2694 and the English list). The sheep ledger is read from the
        // animal-market accumulations the dispatcher threads.
        CardDefinition {
            use_limit: None,
            id: "E059".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::AfterWorkerGainPerMarketAnimal {
                space: Space::DayLaborer,
                market: Space::SheepMarket,
                good: Good::Food,
                amount: 1,
                cap: 4,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E067 穀物袋 (Grain Bag): cost 1 reed, 1 bonus point. Each time the
        // owner uses the Grain Seeds action space, gain 1 grain per baking
        // improvement the owner has (BGA wiki E067 p=2686 and the English list:
        // fireplace / cooking hearth / clay oven / stone oven).
        CardDefinition {
            use_limit: None,
            id: "E067".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Reed, 1)],
            points: 1,
            effects: vec![CardEffect::AfterWorkerGainPerBakingImprovement {
                space: Space::GrainSeeds,
                good: Good::Grain,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E116 もみの木切り (Fir Cutter): no cost, 0 points. On play gain 1 food
        // immediately; each time the owner uses an animal accumulation space
        // with their 1st/2nd/3rd/4th/5th person, gain 1/1/2/2/3 wood (BGA wiki
        // E116 p=2637 and the English list). The on-play gain is the plain
        // OnPlayGain; the wood rows read the worker ordinal and the animal
        // markets, which pay no good accumulation so no pre-count applies.
        CardDefinition {
            use_limit: None,
            id: "E116".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::AfterWorkerOrdinalAccumulationGain {
                    matcher: AccumulationMatcher::Livestock,
                    tiers: vec![
                        (None, vec![(Good::Wood, 1)]),
                        (None, vec![(Good::Wood, 1)]),
                        (None, vec![(Good::Wood, 2)]),
                        (None, vec![(Good::Wood, 2)]),
                        (None, vec![(Good::Wood, 3)]),
                    ],
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E068 サクランボ果樹園 (Cherry Orchard): minor improvement, no cost, 0 VP.
        // This card is a field where wood can be sown like grain.
        // When last wood is harvested, gain 1 vegetable.
        CardDefinition {
            use_limit: None,
            id: "E068".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayCreateCardField {
                allowed_crops: vec![Crop::Grain], // wood sown like grain
                planting_multiplier: 1,
                field_count_for_scoring: 1,
                sown_like: Some(crate::model::SownLike::Grain),
                resow_opposite_on_empty: false,
                gain_food_on_harvest: false,
                gain_vegetable_on_last_wood: true,
                plow_field_on_last_vegetable: false,
                sow_good: Some(Good::Wood),
                harvest_good: Some(Good::Wood),
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E069 スイカ畑 (Melon Patch): minor improvement, no cost, prereq 2 occupations, 0 VP.
        // This card is a field where only vegetables can be sown.
        // When last vegetable is harvested, plow 1 field.
        CardDefinition {
            use_limit: None,
            id: "E069".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::OnPlayCreateCardField {
                    allowed_crops: vec![Crop::Vegetable],
                    planting_multiplier: 1,
                    field_count_for_scoring: 1,
                    sown_like: Some(crate::model::SownLike::Vegetable),
                    resow_opposite_on_empty: false,
                    gain_food_on_harvest: false,
                    gain_vegetable_on_last_wood: false,
                    plow_field_on_last_vegetable: true,
                    sow_good: None,
                    harvest_good: None,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E070 輪作畑 (Crop Rotation Field): minor improvement, no cost, prereq 1 occupation, 0 VP.
        // This card is a field that accepts grain and vegetable.
        // When last grain/vegetable is removed, immediately sow the opposite type.
        CardDefinition {
            use_limit: None,
            id: "E070".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1),
                },
                CardEffect::OnPlayCreateCardField {
                    allowed_crops: vec![Crop::Grain, Crop::Vegetable],
                    planting_multiplier: 1,
                    field_count_for_scoring: 1,
                    sown_like: None,
                    resow_opposite_on_empty: true,
                    gain_food_on_harvest: false,
                    gain_vegetable_on_last_wood: false,
                    plow_field_on_last_vegetable: false,
                    sow_good: None,
                    harvest_good: None,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E072 アーティチョーク畑 (Artichoke Field): minor improvement, cost 1 wood, prereq 2 occupations, 1 VP.
        // This card is a field. During each harvest field phase, if >= 1 good harvested from this card, gain 1 food.
        CardDefinition {
            use_limit: None,
            id: "E072".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::OnPlayCreateCardField {
                    allowed_crops: vec![Crop::Grain, Crop::Vegetable],
                    planting_multiplier: 1,
                    field_count_for_scoring: 1,
                    sown_like: None,
                    resow_opposite_on_empty: false,
                    gain_food_on_harvest: true,
                    gain_vegetable_on_last_wood: false,
                    plow_field_on_last_vegetable: false,
                    sow_good: None,
                    harvest_good: None,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E080 石の庭 (Rock Garden): minor improvement, no cost, no prereq, 0 VP.
        // Only stone can be planted. Counts as 1 field but plants as 3 fields.
        // Stone is sown and harvested like vegetables.
        CardDefinition {
            use_limit: None,
            id: "E080".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayCreateCardField {
                allowed_crops: vec![Crop::Vegetable], // stone sown like vegetable (using vegetable crop type for stone)
                planting_multiplier: 3,               // plants as 3 fields
                field_count_for_scoring: 1,
                sown_like: Some(crate::model::SownLike::Vegetable),
                resow_opposite_on_empty: false,
                gain_food_on_harvest: false,
                gain_vegetable_on_last_wood: false,
                plow_field_on_last_vegetable: false,
                sow_good: Some(Good::Stone),
                harvest_good: Some(Good::Stone),
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
    ]
}

#[cfg(test)]
mod verified_band_e_tests {
    use super::super::*;
    use crate::model::{CardField, CardFieldCrop, SownLike};

    #[test]
    fn e117_wood_per_harvest_with_wheat_field() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E117".into());
        // 小麦畑がなければ得ない。
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.wood, 0);
        p.farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.wood, 2);
        // 野菜畑や空き畑では発動しない。
        p.farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.wood, 2);
        // 複数の小麦畑でも1収穫につき1回（木2）。
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.wood, 4);
    }

    #[test]
    fn e117_has_no_cost_and_is_absent_from_the_two_player_preset() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E117").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        let preset = verified_basic_card_set(2).unwrap();
        for id in [
            "E107", "E111", "E113", "E117", "E118", "E034", "E035", "E050",
        ] {
            assert!(
                preset.definition(id).is_none(),
                "{id} must stay out of the A/B two-player preset"
            );
        }
    }

    #[test]
    fn e107_food_by_field_count_thresholds() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E107".into());
        // 0〜1畑では得ない。
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 0);
        p.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 0);
        // 2畑→1。
        p.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 1);
        // 6畑→3（最高到達閾値の段階のみ）。
        for cell in p.farm.iter_mut().take(7).skip(3) {
            cell.tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 4);
        // 7畑→4。
        p.farm[7].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 8);
    }

    #[test]
    fn e111_gains_only_while_no_minor_improvement_is_played() {
        let mut set = CardSet {
            definitions: verified_band_e_cards(),
        };
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "minor1".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        let mut p = Player::new(0, 0);
        p.played_cards.push("E111".into());
        start_round_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 1);
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.wood, 1);
        // 小進歩を出した後は両方とも得られない。
        p.played_cards.push("minor1".into());
        start_round_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 1);
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.wood, 1);
    }

    #[test]
    fn e113_vegetable_per_family_growth_space() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E113".into());
        for space in [
            Space::FamilyGrowthWithRoom,
            Space::FamilyGrowthNoRoom,
            Space::ModestFamilyGrowth,
        ] {
            after_worker(&set, &mut p, space).unwrap();
        }
        assert_eq!(p.supply.vegetable, 3);
        // 増員以外のスペースでは得ない。
        after_worker(&set, &mut p, Space::DayLaborer).unwrap();
        assert_eq!(p.supply.vegetable, 3);
    }

    #[test]
    fn e118_wood_per_food_gaining_action_space() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E118".into());
        for space in [
            Space::DayLaborer,
            Space::Fishing,
            Space::TravelingPlayers,
            Space::ResourceMarket,
        ] {
            after_worker(&set, &mut p, space).unwrap();
        }
        assert_eq!(p.supply.wood, 4);
        // 資材系スペースでは得ない。
        after_worker(&set, &mut p, Space::Forest).unwrap();
        after_worker(&set, &mut p, Space::GrainSeeds).unwrap();
        assert_eq!(p.supply.wood, 4);
    }

    #[test]
    fn e034_two_points_only_when_every_farmyard_cell_is_used() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E034".into());
        // Default farm has two Room cells and 13 Empty cells -> not all used.
        assert_eq!(end_game_bonus(&set, &p), 0);
        // Fill most cells but leave one Empty -> still 0 (boundary: 14 of 15).
        for cell in p.farm.iter_mut().take(14) {
            cell.tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
            };
        }
        assert_eq!(end_game_bonus(&set, &p), 0);
        // All 15 cells used (two rooms + 13 fields) -> +2.
        p.farm[14].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        assert_eq!(end_game_bonus(&set, &p), 2);
        // Pasture tiles also count as used.
        let mut q = Player::new(0, 0);
        q.played_cards.push("E034".into());
        q.farm[0].tile = Tile::Room;
        q.farm[5].tile = Tile::Room;
        for cell in q.farm.iter_mut().skip(1).take(4) {
            cell.tile = Tile::Pasture { id: 0 };
        }
        for cell in q.farm.iter_mut().skip(6).take(9) {
            cell.tile = Tile::Pasture { id: 0 };
        }
        assert_eq!(end_game_bonus(&set, &q), 2);
    }

    #[test]
    fn e034_stable_on_empty_counts_as_used() {
        // P2: a stable-on-empty cell (Tile::Empty with stable == true) is
        // occupied by the stable and must count as used for E034.
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E034".into());
        p.farm[0].tile = Tile::Room;
        p.farm[5].tile = Tile::Room;
        for cell in p.farm.iter_mut().skip(1).take(4) {
            cell.tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
            };
        }
        for cell in p.farm.iter_mut().skip(6).take(8) {
            cell.tile = Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1,
            };
        }
        // Cell 14 is an Empty tile carrying a stable: stable-on-empty.
        p.farm[14].tile = Tile::Empty;
        p.farm[14].stable = true;
        assert_eq!(end_game_bonus(&set, &p), 2);

        // Same layout without the stable -> not all used -> 0.
        let mut q = p.clone();
        q.farm[14].stable = false;
        assert_eq!(end_game_bonus(&set, &q), 0);
    }

    #[test]
    fn e034_cost_is_one_wood_and_absent_from_two_player_preset() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E034").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        let preset = verified_basic_card_set(2).unwrap();
        assert!(preset.definition("E034").is_none());
    }

    #[test]
    fn e035_table_pays_two_three_five_for_exactly_four_three_two() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        // 2 family members -> +5.
        let mut p = Player::new(0, 0);
        p.played_cards.push("E035".into());
        assert_eq!(p.family, 2);
        assert_eq!(end_game_bonus(&set, &p), 5);
        // 3 family members -> +3.
        p.family = 3;
        assert_eq!(end_game_bonus(&set, &p), 3);
        // 4 family members -> +2.
        p.family = 4;
        assert_eq!(end_game_bonus(&set, &p), 2);
        // 5 family members -> 0 (printed card pays nothing at 5).
        p.family = 5;
        assert_eq!(end_game_bonus(&set, &p), 0);
        // 1 family member is not a listed row -> 0.
        p.family = 1;
        assert_eq!(end_game_bonus(&set, &p), 0);
    }

    #[test]
    fn e035_cost_is_one_wood_and_absent_from_two_player_preset() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E035").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        let preset = verified_basic_card_set(2).unwrap();
        assert!(preset.definition("E035").is_none());
    }

    #[test]
    fn e032_normal_three_columns_with_room_scores_three() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E032".into());
        // Place rooms in 3 different columns (0, 1, 2).
        // Column c uses cells c, c+5, c+10.
        p.farm[0].tile = Tile::Room; // column 0
        p.farm[6].tile = Tile::Room; // column 1 (1 + 5)
        p.farm[12].tile = Tile::Room; // column 2 (2 + 10)
                                      // Other cells empty -> no more columns with rooms.
        assert_eq!(end_game_bonus(&set, &p), 3);
    }

    #[test]
    fn e032_multiple_rooms_same_column_scores_once() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E032".into());
        // Two rooms in column 0 (cells 0 and 5), one room in column 1 (cell 6).
        p.farm[0].tile = Tile::Room; // column 0
        p.farm[5].tile = Tile::Room; // column 0 (5 + 0)
        p.farm[6].tile = Tile::Room; // column 1
                                     // Column 0 has 2 rooms -> still scores 1. Column 1 scores 1. Total 2.
        assert_eq!(end_game_bonus(&set, &p), 2);
    }

    #[test]
    fn e032_zero_default_rooms_only_scores_one() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E032".into());
        // Default farm has rooms at cells 0 and 5 (both column 0).
        // No additional rooms added -> only column 0 has rooms.
        assert_eq!(end_game_bonus(&set, &p), 1);
    }

    #[test]
    fn e032_fields_pastures_stables_do_not_count_as_rooms() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E032".into());
        // Clear default rooms (cells 0 and 5 are in column 0).
        p.farm[0].tile = Tile::Empty;
        p.farm[5].tile = Tile::Empty;
        // Fill column 0 with a field, column 1 with a pasture, column 2 with a stable.
        p.farm[0].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        }; // column 0
        p.farm[6].tile = Tile::Pasture { id: 0 }; // column 1
        p.farm[12].stable = true; // column 2 (cell 12), stable on empty
        p.farm[12].tile = Tile::Empty;
        // None are Tile::Room -> bonus 0.
        assert_eq!(end_game_bonus(&set, &p), 0);
    }

    #[test]
    fn e032_all_five_columns_with_room_scores_five() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E032".into());
        // Place a room in each of the 5 columns (cells 0, 1, 2, 3, 4).
        for cell in p.farm.iter_mut().take(5) {
            cell.tile = Tile::Room;
        }
        assert_eq!(end_game_bonus(&set, &p), 5);
    }

    #[test]
    fn e032_cost_and_points_and_absent_from_two_player_preset() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E032").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Stone, 2), (Good::Reed, 1)]);
        assert_eq!(card.points, 0);
        let preset = verified_basic_card_set(2).unwrap();
        assert!(preset.definition("E032").is_none());
    }
    /// Run one completed worker action through the engine's after-worker scan
    /// (the firing point the sow effects are wired to), with the sow payload
    /// the engine would extract for sow spaces.
    fn dispatch_sow_action(
        set: &CardSet,
        p: &mut Player,
        space: Space,
        sow_detail: Option<crate::engine::Detail>,
    ) {
        use crate::pending::PendingDecision;
        let mut cards = crate::cards::CardState::default();
        let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
        players[0] = std::mem::replace(p, Player::new(0, 0));
        let mut improvement_market = vec![];
        let mut delayed_well = std::collections::BTreeMap::new();
        let mut event_budget = 64u32;
        let mut card_uses = std::collections::BTreeMap::new();
        let mut card_uses_game = std::collections::BTreeMap::new();
        let card_use_limits = std::collections::BTreeMap::new();
        let mut pending: Option<PendingDecision> = None;
        crate::card_events::dispatch_after_worker(
            set,
            0,
            space,
            sow_detail,
            &mut cards,
            &mut players,
            &mut improvement_market,
            &mut delayed_well,
            1,
            0,
            &std::collections::BTreeSet::new(),
            &mut std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            false,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        *p = std::mem::replace(&mut players[0], Player::new(0, 0));
    }

    fn sow(plantings: Vec<(usize, Crop)>) -> Option<crate::engine::Detail> {
        Some(crate::engine::Detail::Sow {
            plantings: plantings
                .into_iter()
                .map(|(cell, crop)| crate::engine::Plant {
                    cell,
                    crop,
                    card_field_id: None,
                    pasture_id: None,
                    extra: false,
                })
                .collect(),
            bake: 0,
        })
    }

    #[test]
    fn e050_food_per_distinct_crop_sown() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E050".into());
        p.supply.grain = 2;
        p.supply.vegetable = 2;
        // Sow 1 grain: 1 distinct crop -> 1 food
        dispatch_sow_action(&set, &mut p, Space::GrainSeeds, sow(vec![(1, Crop::Grain)]));
        assert_eq!(p.supply.food, 1);
        // Sow 1 vegetable: 1 distinct crop -> 1 food (total 2)
        dispatch_sow_action(
            &set,
            &mut p,
            Space::VegetableSeeds,
            sow(vec![(2, Crop::Vegetable)]),
        );
        assert_eq!(p.supply.food, 2);
        // Verify card definition
        let card = set.definition("E050").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.effects.len(), 1);
        matches!(
            card.effects[0],
            CardEffect::AfterSowGainPerDistinctCrop { amount: 1 }
        );
    }

    /// 境界（単一種）: two plantings of the SAME crop still count one distinct
    /// type -> exactly 1 food per action.
    #[test]
    fn e050_two_plantings_of_same_crop_give_one_food() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E050".into());
        dispatch_sow_action(
            &set,
            &mut p,
            Space::GrainSeeds,
            sow(vec![(1, Crop::Grain), (2, Crop::Grain)]),
        );
        assert_eq!(p.supply.food, 1);
    }

    /// 境界（複数種）: one cultivation sowing both grain and vegetable yields
    /// 2 food in a single action.
    #[test]
    fn e050_two_distinct_crops_in_one_action_give_two_food() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E050".into());
        dispatch_sow_action(
            &set,
            &mut p,
            Space::Cultivation,
            Some(crate::engine::Detail::Cultivate {
                plow: Some(5),
                plantings: vec![
                    crate::engine::Plant {
                        cell: 1,
                        crop: Crop::Grain,
                        card_field_id: None,
                        pasture_id: None,
                        extra: false,
                    },
                    crate::engine::Plant {
                        cell: 2,
                        crop: Crop::Vegetable,
                        card_field_id: None,
                        pasture_id: None,
                        extra: false,
                    },
                ],
            }),
        );
        assert_eq!(p.supply.food, 2);
    }

    /// 不発: non-sow actions never carry a sow payload and never fire E050.
    #[test]
    fn e050_not_triggered_by_non_sow_action() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E050".into());
        dispatch_sow_action(&set, &mut p, Space::Forest, None);
        after_worker(&set, &mut p, Space::DayLaborer).unwrap();
        assert_eq!(p.supply.food, 0);
    }

    // ---- E068 サクランボ果樹園 (Cherry Orchard): wood sown/harvested like grain,
    // last wood -> 1 vegetable ----

    #[test]
    fn e068_last_wood_gives_vegetable() {
        let s = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E068".to_string());
        p.card_fields.insert(
            "E068".to_string(),
            CardField {
                card_id: "E068".to_string(),
                allowed_crops: vec![Crop::Grain], // wood sown like grain
                planting_multiplier: 1,
                field_count_for_scoring: 1,
                crop: Some(CardFieldCrop {
                    kind: Crop::Grain,
                    remaining: 1,
                }),
                sown_like: Some(SownLike::Grain),
                resow_opposite_on_empty: false,
                gain_food_on_harvest: false,
                gain_vegetable_on_last_wood: true,
                plow_field_on_last_vegetable: false,
                sow_good: Some(Good::Wood),
                harvest_good: Some(Good::Wood),
            },
        );
        harvest_card_fields(&s, &mut p).unwrap();
        assert_eq!(p.supply.wood, 1, "harvesting last wood yields wood");
        assert_eq!(p.supply.vegetable, 1, "last wood grants 1 vegetable");
        assert!(
            p.card_fields["E068"].crop.is_none(),
            "field emptied after last harvest"
        );
    }

    // ---- E069 スイカ畑 (Melon Patch): vegetable-only field, last vegetable -> plow 1 field ----

    #[test]
    fn e069_last_vegetable_plows_field() {
        let s = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E069".to_string());
        p.card_fields.insert(
            "E069".to_string(),
            CardField {
                card_id: "E069".to_string(),
                allowed_crops: vec![Crop::Vegetable],
                planting_multiplier: 1,
                field_count_for_scoring: 1,
                crop: Some(CardFieldCrop {
                    kind: Crop::Vegetable,
                    remaining: 1,
                }),
                sown_like: Some(SownLike::Vegetable),
                resow_opposite_on_empty: false,
                gain_food_on_harvest: false,
                gain_vegetable_on_last_wood: false,
                plow_field_on_last_vegetable: true,
                sow_good: None,
                harvest_good: None,
            },
        );
        // An existing empty field adjacent to an empty cell so plow_field has a spot.
        p.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        let fields_before = p.fields();
        harvest_card_fields(&s, &mut p).unwrap();
        assert_eq!(
            p.supply.vegetable, 1,
            "harvesting last vegetable yields vegetable"
        );
        assert_eq!(
            p.fields(),
            fields_before + 1,
            "last vegetable plows 1 field"
        );
        assert!(
            p.card_fields["E069"].crop.is_none(),
            "field emptied after last harvest"
        );
    }

    #[test]
    fn e069_last_vegetable_plow_skips_when_farm_full() {
        // "畑1を耕すことができる" is optional: with no plowable spot (farm grid
        // full) the ability silently does nothing and the harvest step still
        // succeeds without losing any other harvest.
        let s = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E069".to_string());
        p.card_fields.insert(
            "E069".to_string(),
            CardField {
                card_id: "E069".to_string(),
                allowed_crops: vec![Crop::Vegetable],
                planting_multiplier: 1,
                field_count_for_scoring: 1,
                crop: Some(CardFieldCrop {
                    kind: Crop::Vegetable,
                    remaining: 1,
                }),
                sown_like: Some(SownLike::Vegetable),
                resow_opposite_on_empty: false,
                gain_food_on_harvest: false,
                gain_vegetable_on_last_wood: false,
                plow_field_on_last_vegetable: true,
                sow_good: None,
                harvest_good: None,
            },
        );
        // A second standing card field must still be harvested in the same pass.
        p.played_cards.push("E068".to_string());
        p.card_fields.insert(
            "E068".to_string(),
            CardField {
                card_id: "E068".to_string(),
                allowed_crops: vec![Crop::Grain], // wood sown like grain
                planting_multiplier: 1,
                field_count_for_scoring: 1,
                crop: Some(CardFieldCrop {
                    kind: Crop::Grain,
                    remaining: 2,
                }),
                sown_like: Some(SownLike::Grain),
                resow_opposite_on_empty: false,
                gain_food_on_harvest: false,
                gain_vegetable_on_last_wood: true,
                plow_field_on_last_vegetable: false,
                sow_good: Some(Good::Wood),
                harvest_good: Some(Good::Wood),
            },
        );
        // Fill the whole farm grid: no empty, non-stable cell remains.
        for cell in p.farm.iter_mut() {
            cell.tile = Tile::Room;
        }
        assert!(!p.can_plow_field(), "farm full: no plowable spot");
        harvest_card_fields(&s, &mut p)
            .unwrap_or_else(|e| panic!("harvest must not fail on a full farm: {e}"));
        assert_eq!(
            p.supply.vegetable, 1,
            "harvesting last vegetable yields vegetable"
        );
        assert_eq!(p.supply.wood, 1, "the other card field was still harvested");
        assert!(
            p.card_fields["E069"].crop.is_none(),
            "field emptied after last harvest"
        );
        // fields() counts the two card fields themselves; the farm grid must
        // have gained no plowed field.
        assert_eq!(
            p.fields(),
            2,
            "only the two card fields count; no farm field was plowed"
        );
        assert!(
            p.farm.iter().all(|c| !matches!(c.tile, Tile::Field { .. })),
            "no farm-grid field was plowed on a full farm"
        );
    }

    // ---- E070 輪作畑 (Crop Rotation Field): last crop removed -> resow opposite ----

    #[test]
    fn e070_last_grain_resows_vegetable() {
        let s = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.supply.grain = 0;
        p.supply.vegetable = 1;
        p.played_cards.push("E070".to_string());
        p.card_fields.insert(
            "E070".to_string(),
            CardField {
                card_id: "E070".to_string(),
                allowed_crops: vec![Crop::Grain, Crop::Vegetable],
                planting_multiplier: 1,
                field_count_for_scoring: 1,
                crop: Some(CardFieldCrop {
                    kind: Crop::Grain,
                    remaining: 1,
                }),
                sown_like: None,
                resow_opposite_on_empty: true,
                gain_food_on_harvest: false,
                gain_vegetable_on_last_wood: false,
                plow_field_on_last_vegetable: false,
                sow_good: None,
                harvest_good: None,
            },
        );
        harvest_card_fields(&s, &mut p).unwrap();
        assert_eq!(p.supply.grain, 1, "harvested 1 grain remains");
        assert_eq!(p.supply.vegetable, 0, "paid 1 vegetable to resow");
        assert_eq!(
            p.card_fields["E070"].crop.as_ref().unwrap().kind,
            Crop::Vegetable,
            "resowed opposite type (vegetable)"
        );
    }

    #[test]
    fn e070_partial_removal_no_resow() {
        let s = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E070".to_string());
        p.card_fields.insert(
            "E070".to_string(),
            CardField {
                card_id: "E070".to_string(),
                allowed_crops: vec![Crop::Grain, Crop::Vegetable],
                planting_multiplier: 1,
                field_count_for_scoring: 1,
                crop: Some(CardFieldCrop {
                    kind: Crop::Grain,
                    remaining: 2,
                }),
                sown_like: None,
                resow_opposite_on_empty: true,
                gain_food_on_harvest: false,
                gain_vegetable_on_last_wood: false,
                plow_field_on_last_vegetable: false,
                sow_good: None,
                harvest_good: None,
            },
        );
        harvest_card_fields(&s, &mut p).unwrap();
        assert_eq!(
            p.card_fields["E070"].crop.as_ref().unwrap().kind,
            Crop::Grain,
            "partial removal does not resow"
        );
        assert_eq!(
            p.card_fields["E070"].crop.as_ref().unwrap().remaining,
            1,
            "one load remains"
        );
    }

    // ---- E072 アーティチョーク畑 (Artichoke Field): >=1 harvested -> 1 food ----

    #[test]
    fn e072_harvest_gives_food() {
        let s = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E072".to_string());
        p.card_fields.insert(
            "E072".to_string(),
            CardField {
                card_id: "E072".to_string(),
                allowed_crops: vec![Crop::Grain, Crop::Vegetable],
                planting_multiplier: 1,
                field_count_for_scoring: 1,
                crop: Some(CardFieldCrop {
                    kind: Crop::Grain,
                    remaining: 2,
                }),
                sown_like: None,
                resow_opposite_on_empty: false,
                gain_food_on_harvest: true,
                gain_vegetable_on_last_wood: false,
                plow_field_on_last_vegetable: false,
                sow_good: None,
                harvest_good: None,
            },
        );
        harvest_card_fields(&s, &mut p).unwrap();
        assert_eq!(p.supply.food, 1, ">=1 harvested from this card -> 1 food");
    }

    #[test]
    fn e072_no_harvest_no_food() {
        let s = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E072".to_string());
        p.card_fields.insert(
            "E072".to_string(),
            CardField {
                card_id: "E072".to_string(),
                allowed_crops: vec![Crop::Grain, Crop::Vegetable],
                planting_multiplier: 1,
                field_count_for_scoring: 1,
                crop: None,
                sown_like: None,
                resow_opposite_on_empty: false,
                gain_food_on_harvest: true,
                gain_vegetable_on_last_wood: false,
                plow_field_on_last_vegetable: false,
                sow_good: None,
                harvest_good: None,
            },
        );
        harvest_card_fields(&s, &mut p).unwrap();
        assert_eq!(p.supply.food, 0, "nothing harvested -> no food");
    }

    // ---- E080 石の庭 (Rock Garden): stone sown/harvested like vegetable,
    // plants as 3 fields, counts as 1 field ----

    #[test]
    fn e080_sow_and_harvest_stone() {
        let s = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.supply.stone = 1;
        p.played_cards.push("E080".to_string());
        p.card_fields.insert(
            "E080".to_string(),
            CardField {
                card_id: "E080".to_string(),
                allowed_crops: vec![Crop::Vegetable], // stone sown like vegetable
                planting_multiplier: 3,
                field_count_for_scoring: 1,
                crop: None,
                sown_like: Some(SownLike::Vegetable),
                resow_opposite_on_empty: false,
                gain_food_on_harvest: false,
                gain_vegetable_on_last_wood: false,
                plow_field_on_last_vegetable: false,
                sow_good: Some(Good::Stone),
                harvest_good: Some(Good::Stone),
            },
        );
        crate::engine::sow(
            &mut p,
            &[crate::engine::Plant {
                cell: 0,
                crop: Crop::Vegetable,
                card_field_id: Some("E080".to_string()),
                pasture_id: None,
                extra: false,
            }],
        )
        .unwrap();
        assert_eq!(p.supply.stone, 0, "sowing stone pays 1 stone");
        assert_eq!(
            p.card_fields["E080"].crop.as_ref().unwrap().remaining,
            6,
            "stone field holds 6 (3 fields x 2)"
        );
        // Counts as exactly 1 field for scoring.
        assert_eq!(p.fields(), 1, "E080 counts as 1 field");

        harvest_card_fields(&s, &mut p).unwrap();
        assert_eq!(p.supply.stone, 1, "harvesting stone yields stone");
        assert_eq!(
            p.card_fields["E080"].crop.as_ref().unwrap().remaining,
            5,
            "one load harvested"
        );
    }
}
