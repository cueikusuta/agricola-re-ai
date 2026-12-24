//! Unit tests extracted from `src/cards/band_b.rs`.

#[cfg(test)]
mod verified_band_b_tests {
    use super::super::super::*;

    #[test]
    fn b019_catalog_and_spec_agree_on_prerequisite_and_tile_limit() {
        let card = card_definition("B019").expect("B019 in catalog");
        let spec: serde_json::Value =
            serde_json::from_str(include_str!("../../data/bga-card-specs/B019.json")).unwrap();
        let play = &spec["play"];
        assert_eq!(card.cost, vec![(Good::Wood, 2)]);
        assert_eq!(
            play["cost"],
            serde_json::json!([{"good": "wood", "amount": 2}])
        );
        assert_eq!(
            play["prerequisites"],
            serde_json::json!([{"predicate": "occupation_count", "params": {"n": 1}}])
        );

        // Each visit offers a choice. Only the two tiles limit successful placements.
        assert!(card.use_limit.is_none());
        assert_eq!(
            card.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1),
                },
                CardEffect::OnPlayPlaceFieldTilesOnCard { amount: 2 },
                CardEffect::AfterWorkerPlowExtraFromCard {
                    space: Space::Farmland,
                    max: 1,
                },
            ]
        );
        let stock = &spec["effects"][0];
        assert_eq!(stock["frequency"], "once_per_play");
        assert_eq!(stock["steps"][0]["params"]["amount"], 2);
        let offer = &spec["effects"][1];
        assert_eq!(offer["conditions"][0]["params"]["space"], "farmland");
        assert_eq!(offer["frequency"], "every_use");
        assert_eq!(offer["optional"], true);
        assert_eq!(offer["steps"][0]["params"]["max"], 1);
    }

    /// Combined CardSet for band B tests that need band A prerequisites (e.g., B068 needs 2 occupations from band A).
    #[allow(dead_code)]
    fn band_b_test_card_set() -> CardSet {
        let mut definitions = Vec::new();
        definitions.extend(verified_band_a_cards());
        definitions.extend(verified_band_b_cards());
        CardSet { definitions }
    }

    fn applied(card_id: &str, spaces: &[Space], _players: usize) -> Player {
        let definitions = verified_band_b_cards();
        let mut player = Player::new(0, 0);
        player.played_cards.push(card_id.to_string());
        let set = CardSet { definitions };
        for &space in spaces {
            after_worker(&set, &mut player, space).unwrap();
        }
        player
    }

    fn b141_game(clay: u32) -> crate::model::Game {
        use crate::model::{Config, Game};

        let b141 = verified_band_b_cards()
            .into_iter()
            .find(|card| card.id == "B141")
            .unwrap();
        let mut definitions = vec![b141];
        let mut hands = vec![vec!["B141".to_owned()], vec![], vec![]];
        for index in 1..42 {
            let id = format!("Filler{index}");
            hands[index % 3].push(id.clone());
            definitions.push(CardDefinition {
                use_limit: None,
                id,
                kind: if index < 21 {
                    CardKind::Occupation
                } else {
                    CardKind::MinorImprovement
                },
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            });
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 3,
                seed: 11,
                additional_action_space_enabled: false,
            },
            CardSet { definitions },
            hands,
            0,
        )
        .unwrap();
        game.public.players[0].supply.set(Good::Clay, clay);
        game
    }

    fn b141_action(option: Option<usize>) -> crate::engine::Action {
        use crate::engine::{Action, Detail};

        let card_id = "B141".to_owned();
        Action {
            space: Space::Lessons,
            detail: match option {
                Some(option) => Detail::PlayOccupationChoice { card_id, option },
                None => Detail::PlayOccupation { card_id },
            },
        }
    }

    #[test]
    fn b141_exchange_or_decline_registers_one_field_for_owner() {
        use crate::card_field::CardFieldSpec;

        for (clay, choice, remaining, grain) in [
            (0, Some(0), 0, 1),
            (2, Some(1), 1, 2),
            (3, Some(2), 0, 3),
            (3, None, 3, 0),
        ] {
            let mut game = b141_game(clay);
            game.apply(b141_action(choice)).unwrap();
            let owner = &game.public.players[0];
            assert_eq!(owner.supply.get(Good::Clay), remaining);
            assert_eq!(owner.supply.get(Good::Grain), grain);
            assert_eq!(owner.card_fields.len(), 1);
            assert_eq!(owner.card_fields[0].spec, CardFieldSpec::standard("B141"));
            for other in &game.public.players[1..] {
                assert!(other.card_fields.is_empty());
                assert_eq!(other.supply.get(Good::Grain), 0);
            }
        }
    }

    #[test]
    fn b141_rejects_unaffordable_and_unknown_tiers() {
        for (clay, option) in [(0, 1), (2, 2), (3, 3)] {
            let mut game = b141_game(clay);
            assert!(game.apply(b141_action(Some(option))).is_err());
            let owner = &game.public.players[0];
            assert!(owner.card_fields.is_empty());
            assert_eq!(owner.supply.get(Good::Clay), clay);
            assert_eq!(owner.supply.get(Good::Grain), 0);
        }
    }

    fn b113_game(food: u32) -> crate::model::Game {
        use crate::model::{Config, Game};

        let b113 = verified_band_b_cards()
            .into_iter()
            .find(|card| card.id == "B113")
            .unwrap();
        let mut definitions = vec![b113];
        let mut hands = vec![vec!["B113".to_owned()], vec![]];
        for index in 1..28 {
            let id = format!("Filler{index}");
            hands[index % 2].push(id.clone());
            definitions.push(CardDefinition {
                use_limit: None,
                id,
                kind: if index < 14 {
                    CardKind::Occupation
                } else {
                    CardKind::MinorImprovement
                },
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            });
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 11,
                additional_action_space_enabled: false,
            },
            CardSet { definitions },
            hands,
            0,
        )
        .unwrap();
        game.public.players[0].supply.set(Good::Food, food);
        game
    }

    fn b113_action(option: Option<usize>) -> crate::engine::Action {
        use crate::engine::{Action, Detail};

        let card_id = "B113".to_owned();
        Action {
            space: Space::Lessons,
            detail: match option {
                Some(option) => Detail::PlayOccupationChoice { card_id, option },
                None => Detail::PlayOccupation { card_id },
            },
        }
    }

    #[test]
    fn b113_purchase_or_decline_always_registers_one_standard_field() {
        use crate::card_field::CardFieldSpec;

        for (choice, food, remaining, grain, vegetable) in [
            (Some(0), 4, 3, 1, 0),
            (Some(1), 4, 1, 0, 1),
            (Some(2), 4, 4, 0, 0),
            (None, 0, 0, 0, 0),
        ] {
            let mut game = b113_game(food);
            game.apply(b113_action(choice)).unwrap();
            let player = &game.public.players[0];
            assert_eq!(player.supply.get(Good::Food), remaining);
            assert_eq!(player.supply.get(Good::Grain), grain);
            assert_eq!(player.supply.get(Good::Vegetable), vegetable);
            assert_eq!(player.card_fields.len(), 1);
            assert_eq!(player.card_fields[0].spec, CardFieldSpec::standard("B113"));
            assert!(game.public.players[1].card_fields.is_empty());
        }
    }

    #[test]
    fn b113_rejects_unaffordable_or_unknown_purchase() {
        for (food, option) in [(0, 0), (2, 1), (4, 3)] {
            let mut game = b113_game(food);
            assert!(game.apply(b113_action(Some(option))).is_err());
            assert!(game.public.players[0].card_fields.is_empty());
            assert_eq!(game.public.players[0].supply.get(Good::Food), food);
        }
    }

    #[test]
    fn b113_lessons_fee_is_unavailable_for_purchase() {
        let mut game = b113_game(3);
        let result = game.play_occupation_with_fee(0, "B113", Some(1), 1, None, None);
        assert!(result.is_err());
        assert!(game.public.players[0].card_fields.is_empty());
    }

    #[test]
    fn b122_stone_from_clay_spaces_clay_from_stone_spaces() {
        // B122: clay_pit/hollow -> stone; western/eastern_quarry -> clay
        let p = applied(
            "B122",
            &[
                Space::ClayPit,
                Space::Hollow,
                Space::WesternQuarry,
                Space::EasternQuarry,
            ],
            2,
        );
        assert_eq!(p.supply.stone, 2); // clay_pit + hollow
        assert_eq!(p.supply.clay, 2); // western_quarry + eastern_quarry
        assert_eq!(p.supply.wood, 0);
        assert_eq!(p.supply.reed, 0);
    }

    #[test]
    fn b122_not_triggered_by_other_spaces() {
        let p = applied(
            "B122",
            &[
                Space::Forest,
                Space::ReedBank,
                Space::Fishing,
                Space::DayLaborer,
            ],
            2,
        );
        assert_eq!(p.supply.stone, 0);
        assert_eq!(p.supply.clay, 0);
    }

    #[test]
    fn b122_playable_at_all_player_counts() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let card = set.definition("B122").unwrap();
        // No MinimumPlayers prerequisite, so playable at 2, 3, 4
        for players in [2, 3, 4] {
            let p = Player::new(0, 0);
            assert!(
                can_play(&set, card, &p, 1, 0),
                "B122 should be playable at {players} players"
            );
        }
    }

    #[test]
    fn b142_vegetable_from_grain_seeds_only() {
        let p = applied(
            "B142",
            &[Space::GrainSeeds, Space::Farmland, Space::GrainUtilization],
            3,
        );
        assert_eq!(p.supply.vegetable, 1); // only grain_seeds triggers
        assert_eq!(p.supply.grain, 0);
        assert_eq!(p.supply.food, 0);
    }

    #[test]
    fn b142_not_triggered_by_other_spaces() {
        let p = applied(
            "B142",
            &[
                Space::Forest,
                Space::ClayPit,
                Space::VegetableSeeds,
                Space::Cultivation,
            ],
            3,
        );
        assert_eq!(p.supply.vegetable, 0);
    }

    #[test]
    fn b142_requires_three_players() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let card = set.definition("B142").unwrap();
        let has_min_players = card.effects.iter().any(|e| {
            matches!(
                e,
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3)
                }
            )
        });
        assert!(
            has_min_players,
            "B142 should have MinimumPlayers(3) prerequisite"
        );
        let p = Player::new(0, 0);
        assert!(
            can_play(&set, card, &p, 1, 0),
            "B142 should be playable via can_play"
        );
    }

    #[test]
    fn b144_not_triggered_by_other_spaces() {
        let p = applied(
            "B144",
            &[
                Space::Forest,
                Space::WesternQuarry,
                Space::ReedBank,
                Space::Fishing,
            ],
            3,
        );
        assert_eq!(p.supply.wood, 0);
        assert_eq!(p.supply.reed, 0);
    }

    #[test]
    fn b144_wood_from_clay_spaces_reed_from_clay_pit() {
        // B144: clay_pit/hollow -> wood; clay_pit -> reed
        let p = applied("B144", &[Space::ClayPit, Space::Hollow, Space::ClayPit], 3);
        assert_eq!(p.supply.wood, 3); // clay_pit + hollow + clay_pit
        assert_eq!(p.supply.reed, 2); // clay_pit + clay_pit
        assert_eq!(p.supply.clay, 0);
        assert_eq!(p.supply.stone, 0);
    }

    #[test]
    fn b144_requires_three_players() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let card = set.definition("B144").unwrap();
        let has_min_players = card.effects.iter().any(|e| {
            matches!(
                e,
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3)
                }
            )
        });
        assert!(
            has_min_players,
            "B144 should have MinimumPlayers(3) prerequisite"
        );
        let p = Player::new(0, 0);
        assert!(
            can_play(&set, card, &p, 1, 0),
            "B144 should be playable via can_play"
        );
    }

    #[test]
    fn band_b_cards_are_absent_from_the_two_player_preset() {
        let preset = verified_basic_card_set(2).unwrap();
        // A155 sits in the A-deck band pool rather than the B-deck one, but it
        // is covered here too: neither band pool may leak into the A/B
        // two-player preset.
        for id in [
            "B122", "B142", "B144", "B049", "B068", "B058", "A155", "B153",
        ] {
            assert!(
                preset.definition(id).is_none(),
                "{id} must stay out of the A/B two-player preset"
            );
        }
    }

    #[test]
    fn b068_creates_vegetable_only_field() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut hand = vec!["B068".into()];
        let mut p = Player::new(0, 1); // 1 food cost + 2 occupations prereq
                                       // Add 2 occupations to satisfy prerequisite
        p.played_cards.push("B122".into());
        p.played_cards.push("B142".into());
        play(
            &set,
            &mut hand,
            &mut p,
            "B068",
            CardKind::MinorImprovement,
            0,
            0,
        )
        .unwrap();
        assert_eq!(p.fields(), 1, "B068 should create 1 field");
        assert_eq!(
            p.vegetable_only_fields.len(),
            1,
            "B068 field should be vegetable-only"
        );
        assert_eq!(p.supply.food, 0, "food cost paid");
        assert_eq!(p.card_points, 1, "B068 has 1 printed point");
    }

    #[test]
    fn b068_rejects_grain_on_vegetable_only_field() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut hand = vec!["B068".into()];
        let mut p = Player::new(0, 1);
        p.played_cards.push("B122".into());
        p.played_cards.push("B142".into());
        play(
            &set,
            &mut hand,
            &mut p,
            "B068",
            CardKind::MinorImprovement,
            0,
            0,
        )
        .unwrap();
        // Try to sow grain on the vegetable-only field - should fail
        let veg_field_idx = *p.vegetable_only_fields.iter().next().unwrap();
        let result = crate::engine::sow(
            &mut p,
            &[crate::engine::Plant {
                cell: veg_field_idx,
                crop: Crop::Grain,
                extra: false,
            }],
        );
        assert!(
            result.is_err(),
            "grain sow on vegetable-only field should fail"
        );
    }

    #[test]
    fn b068_allows_vegetable_on_vegetable_only_field() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut hand = vec!["B068".into()];
        let mut p = Player::new(0, 1);
        p.played_cards.push("B122".into());
        p.played_cards.push("B142".into());
        play(
            &set,
            &mut hand,
            &mut p,
            "B068",
            CardKind::MinorImprovement,
            0,
            0,
        )
        .unwrap();
        let veg_field_idx = *p.vegetable_only_fields.iter().next().unwrap();
        p.supply.vegetable = 1;
        crate::engine::sow(
            &mut p,
            &[crate::engine::Plant {
                cell: veg_field_idx,
                crop: Crop::Vegetable,
                extra: false,
            }],
        )
        .unwrap();
        assert!(matches!(
            p.farm[veg_field_idx].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                ..
            }
        ));
    }

    #[test]
    fn b068_save_resume_preserves_vegetable_only_field() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut hand = vec!["B068".into()];
        let mut p = Player::new(0, 1);
        p.played_cards.push("B122".into());
        p.played_cards.push("B142".into());
        play(
            &set,
            &mut hand,
            &mut p,
            "B068",
            CardKind::MinorImprovement,
            0,
            0,
        )
        .unwrap();
        let veg_field_idx = *p.vegetable_only_fields.iter().next().unwrap();
        // Serialize and deserialize
        let json = serde_json::to_string(&p).unwrap();
        let p2: Player = serde_json::from_str(&json).unwrap();
        assert_eq!(
            p2.vegetable_only_fields,
            std::collections::BTreeSet::from([veg_field_idx])
        );
        assert!(matches!(
            p2.farm[veg_field_idx].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        ));
    }

    #[test]
    fn b058_is_minor_improvement_costing_wood_one_with_no_prerequisite() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let card = set.definition("B058").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        assert!(
            !card
                .effects
                .iter()
                .any(|e| matches!(e, CardEffect::Prerequisite { .. })),
            "B058 has no prerequisite (spec: prerequisites [])"
        );
        // Exactly the C106 vocabulary: OnPlayGain + HarvestFieldGain
        // (VegetablesHarvested); no new variant, event kind or saved field.
        assert_eq!(
            card.effects,
            vec![
                CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::VegetablesHarvested,
                    good: Good::Food,
                    amount: 1,
                },
            ]
        );
    }

    /// B058-normal: the play path grants food 1 and pays the wood 1 cost.
    #[test]
    fn b058_play_grants_one_food_and_pays_wood_one() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        let mut hand = vec!["B058".to_owned()];
        play(
            &set,
            &mut hand,
            &mut p,
            "B058",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .unwrap();
        assert_eq!(p.supply.food, 1);
        assert_eq!(p.supply.wood, 0, "cost wood 1 is paid");
        assert_eq!(p.played_cards, vec!["B058"]);
    }

    /// B058-harvest: two growing vegetable fields grant 2 extra food; a grain
    /// field and vegetables already standing in the supply must not count.
    #[test]
    fn b058_harvest_grants_one_food_per_taken_vegetable() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("B058".into());
        p.supply.vegetable = 5; // supply stock must never be miscounted
                                // 野菜畑2（生育中）＋麦畑1 → 野菜2に対して食料2。
        p.farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p.farm[3].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 2, "two vegetable fields -> +2 food");
        assert_eq!(p.supply.vegetable, 5, "supply vegetables are untouched");
        assert_eq!(p.supply.grain, 0, "a grain field yields nothing for B058");
    }

    /// B058-zero: a field phase that takes no vegetables grants no food, and
    /// a player without the card never gains the owner's bonus.
    #[test]
    fn b058_harvest_grants_zero_without_taken_vegetables() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("B058".into());
        p.supply.vegetable = 4; // only on supply, not in fields
        p.farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        p.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 0, "grain/empty fields -> no B058 food");
        let mut q = Player::new(1, 0);
        q.farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        harvest_field_rewards(&set, &mut q).unwrap();
        assert_eq!(q.supply.food, 0, "a non-owner never gains B058 food");
    }

    /// B153 寮長 (Housemaster): occupation, no cost, no printed points, the
    /// MinimumPlayers(4) prerequisite plus the doubled-lowest end-game bonus.
    #[test]
    fn b153_is_four_player_occupation_with_doubled_lowest_bonus() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let card = set.definition("B153").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert_eq!(card.cost, vec![]);
        assert_eq!(card.points, 0);
        assert_eq!(
            card.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::MajorImprovementsLowestDoubledThresholds,
                },
            ]
        );
    }

    /// Thresholds 5/7/9/11 pay 1/2/3/4 on the doubled total; the ordinary
    /// major-improvement points are not touched by the bonus.
    #[test]
    fn b153_thresholds_five_seven_nine_eleven() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        // All-1-point majors: n copies double the lowest one, so the doubled
        // total is n + 1 (4/6/8/10 copies land exactly on 5/7/9/11).
        let bonus = |count: usize| {
            let mut p = Player::new(0, 0);
            p.played_cards.push("B153".into());
            p.improvements = vec![Improvement::Fireplace2; count];
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0))
        };
        assert_eq!(bonus(0), 0, "no major improvement -> no bonus");
        assert_eq!(bonus(3), 0, "doubled total 4 < 5");
        assert_eq!(bonus(4), 1, "doubled total 5 -> +1");
        assert_eq!(bonus(5), 1, "doubled total 6 still +1");
        assert_eq!(bonus(6), 2, "doubled total 7 -> +2");
        assert_eq!(bonus(7), 2, "doubled total 8 still +2");
        assert_eq!(bonus(8), 3, "doubled total 9 -> +3");
        assert_eq!(bonus(9), 3, "doubled total 10 still +3");
        assert_eq!(bonus(10), 4, "doubled total 11 -> +4");
    }

    /// The spec's [2, 3, 4] example: double the lowest score (2 -> 4), the
    /// doubled total is 11, and the stacked thresholds pay 4 points.
    #[test]
    fn b153_doubles_the_lowest_score_and_pays_the_top_threshold() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("B153".into());
        p.improvements.extend([
            Improvement::ClayOven,
            Improvement::StoneOven,
            Improvement::Well,
        ]);
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            4,
            "doubled total 11 -> +4"
        );
    }

    /// A tied lowest score is doubled exactly once (BGA plays it that way:
    /// Well + ClayOven + Basketry scores 4+4+2 = 10 -> +3, not 12 -> +4).
    #[test]
    fn b153_doubles_only_one_of_the_tied_lowest_scores() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("B153".into());
        p.improvements.extend([
            Improvement::Well,
            Improvement::ClayOven,
            Improvement::Basketry,
        ]);
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            3,
            "4+4+2 = 10 -> +3"
        );
        // Two tied lowest scores: ClayOven 2 + Basketry 2 tie, StoneOven 3;
        // only one of the tied 2s doubles, so 4+2+3 = 9 -> +3. Doubling
        // both tied scores would give 4+4+3 = 11 -> +4, which BGA does not
        // pay (the wiki play report for 4+2+2 paid 3, not 4).
        let mut q = Player::new(0, 0);
        q.played_cards.push("B153".into());
        q.improvements.extend([
            Improvement::ClayOven,
            Improvement::Basketry,
            Improvement::StoneOven,
        ]);
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&q, 0)),
            3,
            "4+2+3 = 9 -> +3"
        );
        // A lone 1-point major doubles to 2: Well 4 + Fireplace2 -> 4+2 = 6,
        // which clears only the 5 threshold (6 < 7).
        let mut r = Player::new(0, 0);
        r.played_cards.push("B153".into());
        r.improvements
            .extend([Improvement::Well, Improvement::Fireplace2]);
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&r, 0)),
            1,
            "4+2 = 6 -> +1"
        );
    }

    #[test]
    fn b059_metadata_and_effect_shape() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let card = set.definition("B059").expect("B059 must be defined");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        assert!(
            !card
                .effects
                .iter()
                .any(|e| matches!(e, CardEffect::Prerequisite { .. })),
            "B059 has no prerequisites (spec: prerequisites [])"
        );
        assert_eq!(
            card.effects,
            vec![CardEffect::OnPlayGainBySpace {
                space: Space::MajorImprovement,
                good: Good::Food,
                on_space_amount: 4,
                other_amount: 2,
            }]
        );
        assert_eq!(card.effects[0].public_tag(), "on_play_gain_by_space");
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);

        for players in [2, 3, 4] {
            let mut p = Player::new(0, 0);
            p.supply.wood = 1;
            assert!(
                can_play(&set, card, &p, 1, 0),
                "B059 must be playable with 1 wood at {players} players"
            );
            p.supply.wood = 0;
            assert!(
                !can_play(&set, card, &p, 1, 0),
                "B059 must not be playable with 0 wood at {players} players"
            );
        }

        let preset = verified_basic_card_set(2).unwrap();
        assert!(
            preset.definition("B059").is_none(),
            "B059 must stay out of verified_basic_card_set"
        );
    }

    #[test]
    fn b059_dispatch_by_space_grants_expected_food() {
        use crate::card_events::dispatch_play_with_accumulations_and_space;
        use crate::model::{Config, Game};
        use std::collections::{BTreeMap, BTreeSet};

        let mut set = verified_basic_card_set(2).unwrap();
        let b059 = verified_band_b_cards()
            .into_iter()
            .find(|c| c.id == "B059")
            .unwrap();
        set.definitions.push(b059);

        let cases: [(Option<Space>, u32); 5] = [
            (Some(Space::MajorImprovement), 4),
            (Some(Space::MeetingPlace), 2),
            (Some(Space::FamilyGrowthWithRoom), 2),
            (Some(Space::ModestFamilyGrowth), 2),
            (None, 2),
        ];

        for (played_on_space, expected_food) in cases {
            let mut game = Game::with_cards(Config::default(), set.clone()).unwrap();
            game.public.players[0].supply.food = 0;
            game.public.players[0].played_cards.push("B059".to_owned());
            let mut acc = BTreeMap::new();
            let mut delayed_well = BTreeMap::new();
            let used = BTreeSet::new();
            let mut budget = 100;
            let mut uses = BTreeMap::new();
            let limits = BTreeMap::new();
            let mut pending = None;

            dispatch_play_with_accumulations_and_space(
                &set,
                0,
                "B059",
                0,
                &mut game.cards,
                &mut game.public.players,
                &mut acc,
                &mut game.public.improvement_market,
                &mut delayed_well,
                1,
                &used,
                &mut budget,
                &mut uses,
                &limits,
                &mut pending,
                played_on_space == Some(Space::MajorImprovement)
                    || played_on_space == Some(Space::MeetingPlace),
                played_on_space,
                &game.public.accumulations,
                &mut game.public.card_stacks,
                &mut game.public.card_uses_game,
            )
            .expect("B059 dispatch must succeed");

            assert_eq!(
                game.public.players[0].supply.food, expected_food,
                "played_on_space={played_on_space:?} must grant {expected_food} food"
            );
            assert!(pending.is_none());
        }
    }

    /// B147 緑衣の狩人 (Green Huntsman): occupation, no cost, 0 points, the
    /// MinimumPlayers(3) prerequisite (spec eligibility "2": "no") and one
    /// AfterWorkerOptionalPayGoodGainAnimal row per wood accumulation space
    /// (Forest / Copse / Grove), each paying 1 grain for 1 boar.
    #[test]
    fn b147_is_three_plus_player_occupation_with_three_wood_space_rows() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let card = set.definition("B147").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert_eq!(card.cost, vec![]);
        assert_eq!(card.points, 0);
        assert_eq!(
            card.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::AfterWorkerOptionalPayGoodGainAnimal {
                    space: Space::Forest,
                    pay_good: Good::Grain,
                    pay_amount: 1,
                    animal: Animal::Boar,
                    amount: 1,
                },
                CardEffect::AfterWorkerOptionalPayGoodGainAnimal {
                    space: Space::Copse,
                    pay_good: Good::Grain,
                    pay_amount: 1,
                    animal: Animal::Boar,
                    amount: 1,
                },
                CardEffect::AfterWorkerOptionalPayGoodGainAnimal {
                    space: Space::Grove,
                    pay_good: Good::Grain,
                    pay_amount: 1,
                    animal: Animal::Boar,
                    amount: 1,
                },
            ]
        );
    }

    /// Drive the after-worker dispatch for B147 on `space` with `grain`
    /// in supply and return the paused decision (if any).
    fn b147_after_worker_decision(
        space: Space,
        grain: u32,
    ) -> Option<crate::pending::PendingDecision> {
        use crate::card_events::dispatch_after_worker;
        use crate::cards::CardState;
        use std::collections::BTreeMap;
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("B147".into());
        p.supply.grain = grain;
        let mut cards = CardState::default();
        let mut players = vec![p];
        let mut market = Vec::new();
        let mut well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses: BTreeMap<String, u32> = BTreeMap::new();
        let card_use_limits: BTreeMap<String, u32> = BTreeMap::new();
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            space,
            None,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            5, // round 5
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut BTreeMap::new(),
            &card_use_limits,
            &mut pending,
            true,
            &mut BTreeMap::new(),
        )
        .unwrap();
        pending
    }

    /// Contract data/bga-card-tests/B147.json B147-normal: using a wood
    /// cumulative space with pay_grain true spends exactly 1 grain and gains
    /// exactly 1 boar.
    #[test]
    fn b147_normal_pays_one_grain_for_one_boar() {
        use std::collections::BTreeMap;
        let decision = b147_after_worker_decision(Space::Grove, 2)
            .expect("an affordable owner pauses on the pay decision");
        let mut p = Player::new(0, 0);
        p.supply.grain = 2;
        crate::card_events::apply_after_worker_optional_decision(
            &decision,
            &mut p,
            &mut BTreeMap::new(),
            &mut BTreeMap::new(),
            None,
            5,
            true,
        )
        .expect("optional decision resolution applies");
        assert_eq!(p.supply.grain, 1, "exactly 1 grain is paid");
        assert_eq!(p.animal_count(Animal::Boar), 1, "exactly 1 boar is gained");
    }

    /// Contract data/bga-card-tests/B147.json B147-not-triggered: without
    /// paying grain no boar is gained and nothing is spent.
    #[test]
    fn b147_declined_gains_nothing_and_spends_nothing() {
        use std::collections::BTreeMap;
        let decision = b147_after_worker_decision(Space::Forest, 1)
            .expect("an affordable owner pauses on the pay decision");
        let mut p = Player::new(0, 0);
        p.supply.grain = 1;
        crate::card_events::apply_after_worker_optional_decision(
            &decision,
            &mut p,
            &mut BTreeMap::new(),
            &mut BTreeMap::new(),
            None,
            5,
            false,
        )
        .expect("declining the optional decision succeeds");
        assert_eq!(p.supply.grain, 1, "decline spends nothing");
        assert_eq!(p.animal_count(Animal::Boar), 0, "decline gains no boar");
    }

    /// An owner without grain gets no decision (same board result as a
    /// decline), and a non-wood space never triggers the effect.
    #[test]
    fn b147_not_triggered_without_grain_or_on_other_spaces() {
        assert!(b147_after_worker_decision(Space::Grove, 0).is_none());
        assert!(b147_after_worker_decision(Space::Fishing, 2).is_none());
        assert!(b147_after_worker_decision(Space::ClayPit, 2).is_none());
    }

    /// Copse (林) is the second wood accumulation space row; the headless
    /// one-shot default declines the optional pay (B017/B060 precedent).
    #[test]
    fn b147_copse_row_pays_and_headless_default_declines() {
        use std::collections::BTreeMap;
        let decision = b147_after_worker_decision(Space::Copse, 1)
            .expect("an affordable owner pauses on the pay decision");
        let mut p = Player::new(0, 0);
        p.supply.grain = 1;
        crate::card_events::apply_after_worker_optional_decision(
            &decision,
            &mut p,
            &mut BTreeMap::new(),
            &mut BTreeMap::new(),
            None,
            5,
            true,
        )
        .expect("optional decision resolution applies");
        assert_eq!(p.supply.grain, 0);
        assert_eq!(p.animal_count(Animal::Boar), 1);
        // Headless one-shot default: the optional payment is declined.
        let resolution = decision
            .kind
            .default_resolution()
            .expect("B147 is on the headless decline list");
        assert!(matches!(
            resolution,
            crate::pending::PendingResolution::Custom { .. }
        ));
    }

    /// Issue #2346: paying grain after using a wood accumulation space
    /// resolves the optional effect (1 grain -> 1 boar) and the dispatch
    /// completes (space use is not blocked).
    #[test]
    fn b147_pays_wheat_after_wood_space_resolves() {
        use std::collections::BTreeMap;
        let decision = b147_after_worker_decision(Space::Grove, 2)
            .expect("an affordable owner pauses on the pay decision");
        let mut p = Player::new(0, 0);
        p.supply.grain = 2;
        crate::card_events::apply_after_worker_optional_decision(
            &decision,
            &mut p,
            &mut BTreeMap::new(),
            &mut BTreeMap::new(),
            None,
            5,
            true,
        )
        .expect("optional decision resolution applies");
        assert_eq!(p.supply.grain, 1, "exactly 1 grain is paid");
        assert_eq!(p.animal_count(Animal::Boar), 1, "exactly 1 boar is gained");
    }

    /// Issue #2346: when the owner has zero grain, no decision is offered
    /// (the optional effect does not trigger), and the after-worker
    /// dispatch completes without pausing — the space use itself is not
    /// blocked by the card.
    #[test]
    fn b147_no_trigger_when_wheat_is_zero_and_space_use_still_completes() {
        // No pending decision is created when grain is zero.
        assert!(
            b147_after_worker_decision(Space::Grove, 0).is_none(),
            "no decision when grain is zero"
        );
        assert!(
            b147_after_worker_decision(Space::Forest, 0).is_none(),
            "no decision when grain is zero on Forest"
        );
        assert!(
            b147_after_worker_decision(Space::Copse, 0).is_none(),
            "no decision when grain is zero on Copse"
        );
        // Non-wood spaces never trigger the effect regardless of grain.
        assert!(b147_after_worker_decision(Space::Fishing, 2).is_none());
        assert!(b147_after_worker_decision(Space::ClayPit, 2).is_none());
    }

    // ---------------- B039 機織り機 (Loom) ----------------

    fn b039_set() -> CardSet {
        CardSet {
            definitions: verified_band_b_cards(),
        }
    }

    #[test]
    fn b039_definition_matches_bga_spec() {
        let set = b039_set();
        let card = set.definition("B039").expect("B039 implemented");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 2)]);
        assert_eq!(card.points, 1);
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        assert_eq!(
            card.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::SheepThresholds,
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::SheepPerThree,
                },
            ]
        );
    }

    #[test]
    fn b039_legal_play_requires_two_occupations_and_two_wood() {
        let set = b039_set();
        let mut hand = vec!["B039".to_string()];
        let mut p = Player::new(0, 0);
        p.supply.wood = 2;

        // 0 occupations -> refused.
        assert!(play(
            &set,
            &mut hand,
            &mut p,
            "B039",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .is_err());

        // 1 occupation -> still refused.
        p.played_cards.push("B094".into());
        assert!(play(
            &set,
            &mut hand,
            &mut p,
            "B039",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .is_err());

        // 2 occupations but only 1 wood -> refused (printed cost is 2 wood).
        p.played_cards.push("B111".into());
        p.supply.wood = 1;
        assert!(play(
            &set,
            &mut hand,
            &mut p,
            "B039",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .is_err());

        // 2 occupations and 2 wood -> succeeds and pays 2 wood.
        p.supply.wood = 2;
        play(
            &set,
            &mut hand,
            &mut p,
            "B039",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .unwrap();
        assert_eq!(p.supply.wood, 0);
        assert!(p.played_cards.iter().any(|id| id == "B039"));
    }

    #[test]
    fn b040_legal_play_requires_two_occupations_and_costs_nothing() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let card = set.definition("B040").expect("B040 implemented");
        let mut hand = vec!["B040".to_string()];
        let mut player = Player::new(0, 0);
        player.supply.food = 4;
        player.supply.wood = 3;
        player.supply.clay = 2;
        player.supply.reed = 1;
        let before = player.supply.clone();

        // The unmet condition rejects both availability and execution.
        assert!(!can_play(&set, card, &player, 1, 0));
        assert!(play(
            &set,
            &mut hand,
            &mut player,
            "B040",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .is_err());
        assert_eq!(hand, vec!["B040".to_string()]);
        assert_eq!(player.supply, before);

        // One occupation is still below the printed 2+ threshold.
        player.played_cards.push("B094".into());
        assert!(!can_play(&set, card, &player, 1, 0));

        // Exactly two occupations meet the boundary. The canonical play
        // transaction charges no goods and moves B040 from hand to play.
        player.played_cards.push("B111".into());
        assert!(can_play(&set, card, &player, 1, 0));
        play(
            &set,
            &mut hand,
            &mut player,
            "B040",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .expect("B040 must play with exactly two occupations");
        assert_eq!(player.supply, before, "B040 has no printed play cost");
        assert!(!hand.iter().any(|id| id == "B040"));
        assert!(player.played_cards.iter().any(|id| id == "B040"));
    }

    #[test]
    fn b040_bonus_starts_after_play_and_is_limited_to_fishing_and_reed_bank() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut player = Player::new(0, 0);

        // A qualifying use before the card is played cannot pay retroactively.
        after_worker(&set, &mut player, Space::Fishing).expect("pre-play Fishing dispatch");
        assert_eq!((player.supply.grain, player.supply.wood), (0, 0));

        player.played_cards.push("B040".to_string());
        after_worker(&set, &mut player, Space::Fishing).expect("Fishing trigger");
        after_worker(&set, &mut player, Space::ReedBank).expect("Reed Bank trigger");
        assert_eq!((player.supply.grain, player.supply.wood), (2, 2));

        // A neighboring accumulation space is outside the printed target set.
        after_worker(&set, &mut player, Space::Forest).expect("Forest non-trigger");
        assert_eq!((player.supply.grain, player.supply.wood), (2, 2));
    }

    #[test]
    fn b039_dispatcher_harvest_field_sheep_thresholds() {
        use crate::card_events::dispatch_harvest_field;
        use std::collections::BTreeMap;

        let set = b039_set();
        let cases = [(0u32, 0u32), (1, 1), (3, 1), (4, 2), (6, 2), (7, 3), (9, 3)];
        for (sheep, expected_food) in cases {
            let mut cards = CardState::default();
            let mut players = vec![Player::new(0, 0)];
            players[0].played_cards.push("B039".into());
            if sheep > 0 {
                players[0].pastures.push(crate::model::Pasture {
                    id: 1,
                    cells: vec![5, 6, 7],
                    animal: Some(Animal::Sheep),
                    quantity: sheep,
                });
            }
            let used_spaces = std::collections::BTreeSet::new();
            let mut event_budget = 100;
            let mut card_uses = BTreeMap::new();
            let card_use_limits = BTreeMap::new();
            let mut pending = None;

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
            assert_eq!(
                players[0].supply.food, expected_food,
                "dispatcher harvest food mismatch for {sheep} sheep"
            );
        }

        // Sheep alone never grant field-phase food without B039 in play.
        let mut cards = CardState::default();
        let mut players = vec![Player::new(0, 0)];
        players[0].pastures.push(crate::model::Pasture {
            id: 1,
            cells: vec![5, 6, 7],
            animal: Some(Animal::Sheep),
            quantity: 7,
        });
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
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
        assert_eq!(
            players[0].supply.food, 0,
            "no B039 in play, no field-phase food"
        );
    }

    #[test]
    fn b039_legacy_harvest_field_rewards_match_the_dispatcher() {
        let set = b039_set();
        for (sheep, expected_food) in [(0u32, 0u32), (1, 1), (4, 2), (7, 3)] {
            let mut p = Player::new(0, 0);
            p.played_cards.push("B039".into());
            if sheep > 0 {
                p.pastures.push(crate::model::Pasture {
                    id: 1,
                    cells: vec![5, 6, 7],
                    animal: Some(Animal::Sheep),
                    quantity: sheep,
                });
            }
            harvest_field_rewards(&set, &mut p).unwrap();
            assert_eq!(
                p.supply.food, expected_food,
                "legacy harvest food mismatch for {sheep} sheep"
            );
        }
    }

    #[test]
    fn b039_end_game_bonus_one_point_per_three_sheep() {
        let set = b039_set();
        for (sheep, expected_bonus) in [(0u32, 0i32), (2, 0), (3, 1), (6, 2), (8, 2), (9, 3)] {
            let mut p = Player::new(0, 0);
            p.played_cards.push("B039".into());
            if sheep > 0 {
                p.pastures.push(crate::model::Pasture {
                    id: 1,
                    cells: vec![5, 6, 7],
                    animal: Some(Animal::Sheep),
                    quantity: sheep,
                });
            }
            assert_eq!(
                end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
                expected_bonus,
                "end-game bonus mismatch for {sheep} sheep"
            );
        }
    }

    #[test]
    fn b031_definition_matches_the_printed_card() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let card = set.definition("B031").expect("B031 must be registered");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty(), "B031 is printed without a cost");
        assert_eq!(card.points, 1, "B031 prints 1 victory point");
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert!(
            card.effects.iter().any(|e| matches!(
                e,
                CardEffect::Prerequisite {
                    rule: CardRequirement::HasImprovementAnyOf { improvements }
                } if improvements == &vec![Improvement::Pottery, Improvement::LargePottery]
            )),
            "the printed prerequisite 製陶所(またはその改良進歩) is an OR over the major Pottery and its upgrade 大製陶所 (Large Pottery)"
        );
        assert!(
            card.effects.iter().any(|e| matches!(
                e,
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::UnusedFarmAdjacentPair
                }
            )),
            "the printed scoring effect is the adjacent-unused-pair bonus"
        );
    }

    #[test]
    fn b031_prerequisite_requires_the_major_pottery() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let card = set.definition("B031").expect("B031 must be registered");
        let mut p = Player::new(0, 0);
        assert!(
            !can_play(&set, card, &p, 1, 0),
            "without any major improvement the prerequisite fails"
        );
        p.improvements.push(Improvement::Well);
        assert!(
            !can_play(&set, card, &p, 1, 0),
            "a different major improvement does not satisfy 製陶所"
        );
        p.improvements.push(Improvement::Pottery);
        assert!(
            can_play(&set, card, &p, 1, 0),
            "owning the Pottery satisfies the printed prerequisite"
        );
    }

    #[test]
    fn b031_prerequisite_accepts_the_large_pottery_upgrade() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let card = set.definition("B031").expect("B031 must be registered");
        // 大製陶所 (D060 Large Pottery) satisfies the printed OR prerequisite
        // 「製陶所(またはその改良進歩)」 just like the base Pottery does.
        let mut p = Player::new(0, 0);
        assert!(
            !can_play(&set, card, &p, 1, 0),
            "without any relevant improvement the prerequisite fails"
        );
        p.improvements.push(Improvement::LargePottery);
        assert!(
            can_play(&set, card, &p, 1, 0),
            "owning Large Pottery satisfies the printed OR prerequisite"
        );
        // Either branch of the OR is sufficient; owning both still plays.
        p.improvements.push(Improvement::Pottery);
        assert!(
            can_play(&set, card, &p, 1, 0),
            "owning either improvement satisfies the OR prerequisite"
        );
    }

    #[test]
    fn d060_large_pottery_is_in_the_improvement_vocabulary() {
        // D060 大製陶所 is represented in the Improvement vocabulary so the
        // B031 OR prerequisite can name it. Its printed cost is "return Pottery
        // + 1 clay + 1 stone" (the return part is not expressible in
        // `Improvement::cost` and awaits card-level engine wiring), and it is
        // worth 3 printed victory points.
        assert_eq!(Improvement::LargePottery.id(), "LargePottery");
        assert_eq!(Improvement::LargePottery.points(), 3);
        assert_eq!(
            Improvement::LargePottery.cost(),
            vec![(Good::Clay, 1), (Good::Stone, 1)]
        );
        // It is a card-based improvement, not one of the 10 base major
        // improvements kept in `Improvement::ALL` (the improvement market).
        assert!(!Improvement::ALL.contains(&Improvement::LargePottery));
    }

    #[test]
    fn b031_scoring_two_when_two_unused_spaces_are_adjacent() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("B031".into());
        // Default farm: rooms at cells 0 and 5, the other 13 cells Empty
        // without stables — cells 1 and 6 share an edge, so a pair exists.
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            2,
            "two adjacent unused farmyard spaces grant the printed +2"
        );
        // Without the card in play the bonus cannot fire.
        let q = Player::new(0, 0);
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&q, 0)),
            0
        );
    }

    #[test]
    fn b031_scoring_zero_when_no_two_unused_spaces_touch() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("B031".into());
        // Checkerboard: every even-index cell becomes a field. Orthogonal
        // steps are ±1 and ±5 (both odd), so neighbours always differ in
        // index parity — the remaining Empty cells (all odd indices) can
        // never share an edge.
        for cell in [2usize, 4, 6, 8, 10, 12, 14] {
            p.farm[cell].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            0,
            "isolated unused spaces grant no bonus"
        );
    }

    #[test]
    fn b031_scoring_a_stable_uses_the_empty_space() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("B031".into());
        // Only cells 1 and 6 stay Empty (they share an edge); every other
        // non-room cell becomes a field, so that pair alone carries the +2.
        for cell in [2usize, 3, 4, 7, 8, 9, 10, 11, 12, 13, 14] {
            p.farm[cell].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            2,
            "the adjacent pair scores"
        );
        // A stable on one half of the pair makes that space used, so no two
        // unused spaces remain adjacent.
        p.farm[6].stable = true;
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            0,
            "a stable on the empty space breaks the pair"
        );
    }

    #[test]
    fn b031_is_registered_and_stays_out_of_the_two_player_preset() {
        let registry = build_default_registry().expect("default registry");
        assert!(
            registry.iter().any(|c| c.external_id == "B031"),
            "B031 must be registered from verified_band_b_cards"
        );
        let preset = verified_basic_card_set(2).expect("two-player preset");
        assert!(
            preset.definition("B031").is_none(),
            "the band pool stays out of the A/B two-player preset (experimental pool only)"
        );
    }
}

/// Test module for B-deck simple after-worker cards and their shared pool fixture.
#[cfg(test)]
mod verified_b_afterworker_simple_tests {
    use super::super::super::*;
    use crate::card_events::dispatch_after_worker;
    use crate::cards::CardState;
    use std::collections::BTreeMap;

    fn set() -> CardSet {
        CardSet {
            definitions: verified_b_afterworker_simple_cards(),
        }
    }

    /// Drive the after-worker dispatch and resolve the optional decision
    /// (B017/B060/B063) with the caller's choice. The contract
    /// "use the card" cases accept; the declined cases pass `false`.
    /// Returns the public accumulation map so the B017 accumulation-return
    /// contract (space_wood_delta +2) can be asserted.
    fn after_worker_simple_choice(
        set: &CardSet,
        player: &mut Player,
        space: Space,
        confirmed: bool,
    ) -> BTreeMap<Space, u32> {
        let mut cards = CardState::default();
        let mut players = vec![player.clone()];
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        let mut well = BTreeMap::new();
        let mut mirror = BTreeMap::new();
        let mut accumulations = BTreeMap::new();
        dispatch_after_worker(
            set,
            0,
            space,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut well,
            1,
            0,
            &used_spaces,
            &mut accumulations,
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut BTreeMap::new(),
            &card_use_limits,
            &mut pending,
            true,
            &mut mirror,
        )
        .unwrap();
        if let Some(decision) = pending {
            crate::card_events::apply_after_worker_optional_decision(
                &decision,
                &mut players[0],
                &mut well,
                &mut mirror,
                Some(&mut accumulations),
                1,
                confirmed,
            )
            .expect("optional decision resolution applies");
        }
        *player = players[0].clone();
        accumulations
    }

    fn after_worker_simple(set: &CardSet, player: &mut Player, space: Space) {
        // The accepted case: the owner chooses to use the optional effect.
        after_worker_simple_choice(set, player, space, true);
    }

    // B017 森林鋤 (Forest Plow): cost 1 wood; after using Forest/Copse/Grove,
    // may pay 2 wood to plow 1 field. The wood stays on the accumulation space.
    #[test]
    fn b017_plows_field_on_forest_when_paying_wood() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B017".into());
        p.supply.wood = 3; // 2 for effect + 1 to have some
        let accums = after_worker_simple_choice(&s, &mut p, Space::Forest, true);
        assert_eq!(p.supply.wood, 1); // 3 - 2 paid
                                      // Field should be plowed
        assert!(p.farm.iter().any(|c| matches!(c.tile, Tile::Field { .. })));
        // The paid wood stays on the used accumulation space (spec
        // `return_to: accumulation_space`; contract B017-normal
        // space_wood_delta +2). Only the 2 paid wood returns.
        assert_eq!(accums.get(&Space::Forest).copied(), Some(2));
    }

    // Contract data/bga-card-tests/B017.json B017-normal: setup wood 2 ->
    // wood_delta -2, fields_delta +1, space_wood_delta +2.
    #[test]
    fn b017_paying_wood_returns_it_to_the_accumulation_space() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B017".into());
        p.supply.wood = 2;
        let accums = after_worker_simple_choice(&s, &mut p, Space::Forest, true);
        assert_eq!(p.supply.wood, 0, "wood_delta -2");
        let fields = p
            .farm
            .iter()
            .filter(|c| matches!(c.tile, Tile::Field { .. }))
            .count();
        assert_eq!(fields, 1, "fields_delta +1");
        assert_eq!(
            accums.get(&Space::Forest).copied(),
            Some(2),
            "space_wood_delta +2"
        );
    }

    // Contract B017-declined: setup wood 2, use_card false -> wood_delta 0.
    // The owner can pay but declines: nothing is paid, plowed or accumulated.
    #[test]
    fn b017_declined_when_paying_is_possible() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B017".into());
        p.supply.wood = 2;
        let accums = after_worker_simple_choice(&s, &mut p, Space::Forest, false);
        assert_eq!(p.supply.wood, 2, "a decline pays nothing");
        assert!(
            !p.farm.iter().any(|c| matches!(c.tile, Tile::Field { .. })),
            "a decline plows nothing"
        );
        assert!(
            accums.get(&Space::Forest).copied().unwrap_or(0) == 0,
            "a decline accumulates nothing"
        );
    }

    #[test]
    fn b017_plows_field_on_copse_when_paying_wood() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B017".into());
        p.supply.wood = 3;
        after_worker_simple(&s, &mut p, Space::Copse);
        assert_eq!(p.supply.wood, 1);
        assert!(p.farm.iter().any(|c| matches!(c.tile, Tile::Field { .. })));
    }

    #[test]
    fn b017_plows_field_on_grove_when_paying_wood() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B017".into());
        p.supply.wood = 3;
        after_worker_simple(&s, &mut p, Space::Grove);
        assert_eq!(p.supply.wood, 1);
        assert!(p.farm.iter().any(|c| matches!(c.tile, Tile::Field { .. })));
    }

    #[test]
    fn b017_declined_when_insufficient_wood() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B017".into());
        p.supply.wood = 1; // Not enough to pay 2
        after_worker_simple(&s, &mut p, Space::Forest);
        assert_eq!(p.supply.wood, 1); // No wood spent
                                      // No field plowed
        assert!(!p.farm.iter().any(|c| matches!(c.tile, Tile::Field { .. })));
    }

    #[test]
    fn b017_not_triggered_by_other_spaces() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B017".into());
        p.supply.wood = 5;
        after_worker_simple(&s, &mut p, Space::ClayPit);
        after_worker_simple(&s, &mut p, Space::Fishing);
        after_worker_simple(&s, &mut p, Space::DayLaborer);
        assert_eq!(p.supply.wood, 5); // No wood spent
        assert!(!p.farm.iter().any(|c| matches!(c.tile, Tile::Field { .. })));
    }

    #[test]
    fn b017_cost_and_points() {
        let s = set();
        let card = s.definition("B017").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
    }

    // B047 ニシン鍋 (Herring Pot): cost 1 clay; after using Fishing,
    // place 1 food on each of the next 3 round spaces.
    #[test]
    fn b047_schedules_food_on_next_three_rounds() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B047".into());
        let mut well = BTreeMap::new();
        let mut cards = CardState::default();
        let mut players = vec![p];
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_after_worker(
            &s,
            0,
            Space::Fishing,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut well,
            5, // round 5
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut BTreeMap::new(),
            &card_use_limits,
            &mut pending,
            true,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        // Food scheduled on rounds 6, 7, 8
        assert_eq!(well.get(&6), Some(&vec![0]));
        assert_eq!(well.get(&7), Some(&vec![0]));
        assert_eq!(well.get(&8), Some(&vec![0]));
        assert_eq!(well.get(&9), None);
    }

    #[test]
    fn b047_twice_accumulates() {
        let s = set();
        let mut well = BTreeMap::new();
        let mut cards = CardState::default();
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("B047".into());
        let mut used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        // First Fishing at round 5
        dispatch_after_worker(
            &s,
            0,
            Space::Fishing,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut well,
            5,
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut BTreeMap::new(),
            &card_use_limits,
            &mut pending,
            true,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        used_spaces.clear();
        // Second Fishing at round 5 (same round)
        dispatch_after_worker(
            &s,
            0,
            Space::Fishing,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut well,
            5,
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut BTreeMap::new(),
            &card_use_limits,
            &mut pending,
            true,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        // Each use schedules 3 food, so 2 uses = 6 food on each of rounds 6,7,8
        assert_eq!(well.get(&6), Some(&vec![0, 0]));
        assert_eq!(well.get(&7), Some(&vec![0, 0]));
        assert_eq!(well.get(&8), Some(&vec![0, 0]));
    }

    // P1-2 (PR #425 Round 1 review): a card-scheduled well reservation must
    // land in BOTH `delayed_well` (the source of truth) and the public mirror
    // `well_food_schedule` (PR #265 Finding A — buy_improvement writes both),
    // and `start_round` must grant the real food from the source of truth.
    #[test]
    fn b047_schedule_writes_both_well_maps_and_grants_food() {
        use crate::model::{Config, Game};

        let s = set();
        let mut cards = CardState::default();
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("B047".into());
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        let mut well = BTreeMap::new();
        let mut mirror = BTreeMap::new();
        dispatch_after_worker(
            &s,
            0,
            Space::Fishing,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut well,
            5, // round 5 -> reserves rounds 6, 7, 8
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut BTreeMap::new(),
            &card_use_limits,
            &mut pending,
            true,
            &mut mirror,
        )
        .unwrap();

        // Both maps carry the identical reservation (no public-only divergence).
        for round in [6u8, 7, 8] {
            assert_eq!(
                well.get(&round),
                Some(&vec![0]),
                "delayed_well must hold round {round}"
            );
            assert_eq!(
                mirror.get(&round),
                Some(&vec![0]),
                "public mirror must hold round {round}"
            );
        }
        assert_eq!(well, mirror, "mirror must equal the source of truth");

        // start_round grants the real food from the source of truth and consumes
        // both entries (same pattern as
        // mcts::tests::start_round_preserves_well_and_card_limits).
        let mut game = Game::with_cards(
            Config {
                seed: 7,
                ..Config::default()
            },
            verified_basic_card_set(2).unwrap(),
        )
        .unwrap();
        game.public.round = 5;
        game.delayed_well = well;
        game.public.well_food_schedule = mirror;
        let food_before = game.public.players[0].supply.food;
        game.start_round().expect("start_round must succeed");
        assert_eq!(game.public.round, 6);
        assert_eq!(
            game.public.players[0].supply.food,
            food_before + 1,
            "the reserved well food must be granted when round 6 starts"
        );
        assert!(!game.delayed_well.contains_key(&6));
        assert!(!game.public.well_food_schedule.contains_key(&6));
    }
    #[test]
    fn b047_not_triggered_by_other_spaces() {
        let s = set();
        let mut well = BTreeMap::new();
        let mut cards = CardState::default();
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("B047".into());
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_after_worker(
            &s,
            0,
            Space::Forest,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut well,
            5,
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut BTreeMap::new(),
            &card_use_limits,
            &mut pending,
            true,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        assert!(well.is_empty());
    }

    #[test]
    fn b047_cost_and_points() {
        let s = set();
        let card = s.definition("B047").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Clay, 1)]);
        assert_eq!(card.points, 0);
    }

    // B051 採掘シャベル (Digging Spade): cost 1 wood; playable from round 7;
    // after using a brick (clay) accumulation space (Clay Pit / Hollow), gain
    // food equal to the number of wild boars.
    #[test]
    fn b051_gains_food_per_boar_on_hollow() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B051".into());
        p.pastures.push(crate::model::Pasture {
            id: 0,
            cells: vec![2, 3, 4],
            animal: Some(Animal::Boar),
            quantity: 3,
        });
        after_worker_simple(&s, &mut p, Space::Hollow);
        assert_eq!(p.supply.food, 3); // 3 boars * 1
    }

    #[test]
    fn b051_hollow_and_clay_pit_do_not_stack_on_one_use() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B051".into());
        p.pastures.push(crate::model::Pasture {
            id: 0,
            cells: vec![2, 3, 4],
            animal: Some(Animal::Boar),
            quantity: 2,
        });
        // One Clay Pit use must fire only the Clay Pit entry (food 2, not 4).
        after_worker_simple(&s, &mut p, Space::ClayPit);
        assert_eq!(p.supply.food, 2);
        // A later Hollow use fires the Hollow entry once more.
        after_worker_simple(&s, &mut p, Space::Hollow);
        assert_eq!(p.supply.food, 4);
    }

    #[test]
    fn b051_gains_food_per_boar_on_clay_pit() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B051".into());
        // Add 3 wild boars
        p.pastures.push(crate::model::Pasture {
            id: 0,
            cells: vec![2, 3, 4],
            animal: Some(Animal::Boar),
            quantity: 3,
        });
        after_worker_simple(&s, &mut p, Space::ClayPit);
        assert_eq!(p.supply.food, 3); // 3 boars * 1
    }

    #[test]
    fn b051_zero_when_no_boars() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B051".into());
        after_worker_simple(&s, &mut p, Space::ClayPit);
        assert_eq!(p.supply.food, 0);
    }

    #[test]
    fn b051_round_prerequisite_enforced() {
        let s = set();
        let card = s.definition("B051").unwrap();
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        // Round 6 -> cannot play (minimum round 7)
        assert!(!can_play(&s, card, &p, 6, 0));
        // Round 7 -> can play
        assert!(can_play(&s, card, &p, 7, 0));
    }

    #[test]
    fn b051_too_early_cannot_play() {
        let s = set();
        let card = s.definition("B051").unwrap();
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        // Round 1 -> cannot play
        assert!(!can_play(&s, card, &p, 1, 0));
    }

    #[test]
    fn b051_not_triggered_by_other_spaces() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B051".into());
        p.pastures.push(crate::model::Pasture {
            id: 0,
            cells: vec![2, 3, 4],
            animal: Some(Animal::Boar),
            quantity: 2,
        });
        after_worker_simple(&s, &mut p, Space::Forest);
        after_worker_simple(&s, &mut p, Space::Fishing);
        assert_eq!(p.supply.food, 0);
    }

    #[test]
    fn b051_cost_and_points() {
        let s = set();
        let card = s.definition("B051").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
    }

    // B060 仕込み水 (Brewing Water): free cost; after using Fishing,
    // may pay 1 grain to place 1 food on each of the next 6 round spaces.
    #[test]
    fn b060_schedules_food_on_next_six_rounds_when_paying_grain() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B060".into());
        p.supply.grain = 1;
        let mut well = BTreeMap::new();
        let mut cards = CardState::default();
        let mut players = vec![p];
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_after_worker(
            &s,
            0,
            Space::Fishing,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut well,
            5, // round 5
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut BTreeMap::new(),
            &card_use_limits,
            &mut pending,
            true,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        if let Some(decision) = pending {
            // B060 is optional: the accepted contract cases confirm the pay.
            crate::card_events::apply_after_worker_optional_decision(
                &decision,
                &mut players[0],
                &mut well,
                &mut std::collections::BTreeMap::new(),
                None,
                5,
                true,
            )
            .expect("optional decision resolution applies");
        }
        // Food scheduled on rounds 6, 7, 8, 9, 10, 11
        for r in 6..=11 {
            assert_eq!(well.get(&r), Some(&vec![0]), "round {r} should have food");
        }
        assert_eq!(well.get(&12), None);
        // Grain should be spent
        assert_eq!(players[0].supply.grain, 0);
    }

    // Contract data/bga-card-tests/B060.json B060-decline: setup grain 1,
    // pay_grain false -> rounds_with_food 0. The owner can pay but declines:
    // nothing is paid and nothing is scheduled.
    #[test]
    fn b060_declined_when_paying_is_possible() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B060".into());
        p.supply.grain = 1;
        let mut well = BTreeMap::new();
        let mut cards = CardState::default();
        let mut players = vec![p];
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_after_worker(
            &s,
            0,
            Space::Fishing,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut well,
            5,
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut BTreeMap::new(),
            &card_use_limits,
            &mut pending,
            true,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        let decision = pending.expect("an affordable owner gets the choice");
        crate::card_events::apply_after_worker_optional_decision(
            &decision,
            &mut players[0],
            &mut well,
            &mut std::collections::BTreeMap::new(),
            None,
            5,
            false, // declined
        )
        .expect("optional decision resolution applies");
        assert!(well.is_empty(), "rounds_with_food 0");
        assert_eq!(players[0].supply.grain, 1, "a decline pays nothing");
    }

    #[test]
    fn b060_declined_when_insufficient_grain() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B060".into());
        p.supply.grain = 0; // Cannot pay
        let mut well = BTreeMap::new();
        let mut cards = CardState::default();
        let mut players = vec![p];
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_after_worker(
            &s,
            0,
            Space::Fishing,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut well,
            5,
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut BTreeMap::new(),
            &card_use_limits,
            &mut pending,
            true,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        assert!(well.is_empty(), "no food scheduled when grain not paid");
    }

    #[test]
    fn b060_late_round_schedules_only_up_to_14() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B060".into());
        p.supply.grain = 1;
        let mut well = BTreeMap::new();
        let mut cards = CardState::default();
        let mut players = vec![p];
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        // Round 12 -> schedules on 13, 14 only (15+ don't exist)
        dispatch_after_worker(
            &s,
            0,
            Space::Fishing,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut well,
            12,
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut BTreeMap::new(),
            &card_use_limits,
            &mut pending,
            true,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        if let Some(decision) = pending {
            // B060 is optional: the accepted contract cases confirm the pay.
            crate::card_events::apply_after_worker_optional_decision(
                &decision,
                &mut players[0],
                &mut well,
                &mut std::collections::BTreeMap::new(),
                None,
                12,
                true,
            )
            .expect("optional decision resolution applies");
        }
        assert_eq!(well.get(&13), Some(&vec![0]));
        assert_eq!(well.get(&14), Some(&vec![0]));
        assert_eq!(well.get(&15), None);
        assert_eq!(well.get(&16), None);
    }

    #[test]
    fn b060_headless_fishing_declines_the_grain_payment() {
        let config = crate::model::Config::default();
        let mut game =
            crate::model::Game::with_cards(config, crate::cards::card_set_for_game(2, true))
                .unwrap();
        let seat = game.public.active_player;
        game.public.players[seat].played_cards.push("B060".into());
        game.public.players[seat].supply.grain = 1;
        let action = crate::engine::Action {
            space: Space::Fishing,
            detail: crate::engine::Detail::None,
        };
        let mut headless = game.clone();
        let crate::pending::Transition::Paused(pending) =
            game.apply_with_decisions(action.clone()).unwrap()
        else {
            panic!("the interactive payment must remain available")
        };
        assert_eq!(pending.player, seat);
        game.resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": false}),
        })
        .unwrap();
        headless.apply(action).unwrap();
        assert!(!headless.has_pending());
        assert_eq!(headless.public.players[seat].supply.grain, 1);
        assert_eq!(headless.state_hash(), game.state_hash());
    }

    #[test]
    fn b060_not_triggered_by_other_spaces() {
        let s = set();
        let mut well = BTreeMap::new();
        let mut cards = CardState::default();
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("B060".into());
        players[0].supply.grain = 1;
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_after_worker(
            &s,
            0,
            Space::Forest,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut well,
            5,
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut BTreeMap::new(),
            &card_use_limits,
            &mut pending,
            true,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        assert!(well.is_empty());
    }

    #[test]
    fn b060_cost_and_points() {
        let s = set();
        let card = s.definition("B060").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
    }

    // B063 uses the pre-occupation-cost trigger rather than the generic
    // after-worker exchange window.
    #[test]
    fn b063_declares_the_preoccupation_cost_exchange() {
        let s = set();
        let card = s.definition("B063").unwrap();
        assert!(matches!(
            card.effects.as_slice(),
            [CardEffect::BeforePayOccupationCostOptionalExchange {
                space: Space::Lessons,
                give: Good::Grain,
                give_amount: 1,
                receive: Good::Food,
                receive_amount: 4,
            }]
        ));
    }

    #[test]
    fn b063_cost_and_points() {
        let s = set();
        let card = s.definition("B063").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 2)]);
        assert_eq!(card.points, 1);
    }

    // Regression (PR #1857 m7 seeded benchmark): every Lessons use of a B063
    // owner holding grain pauses the play for the printed 「1穀物を食料4個に
    // 変えてもよい」 exchange, and the one-shot `apply` contract (batch runs,
    // the AI policies and the seeded benchmark) cannot represent that pause.
    // The headless default now declines the optional exchange (contract
    // B063-decline), while the interactive path keeps the real decision; both
    // answers must land on the same state hash.
    #[test]
    fn b063_headless_lessons_declines_the_grain_exchange() {
        use crate::engine::{Action, Detail};
        use crate::model::Game;
        use crate::pending::PendingResolution;

        let mut set = verified_basic_card_set(2).unwrap();
        // B063 remains in this deck fixture for pool coverage; its effect now
        // pauses in the pre-occupation-cost window rather than after work.
        let b063 = verified_b_afterworker_simple_cards()
            .into_iter()
            .find(|c| c.id == "B063")
            .unwrap();
        set.definitions.push(b063);
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "B063")
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        // B107 must actually sit in seat 0's hand for the Lessons play below.
        // The occupation pool keeps growing (B121/A121/A125/A116/... now all
        // precede B107), so an index-based take(7) silently drops it and the
        // play fails with "card is not in the player's hand" (CI, 789674a24).
        // Deal B107 explicitly and keep it out of the shared occupation
        // slices so neither seat draws it twice.
        let mut p0_hand = vec!["B063".to_owned(), "B107".to_owned()];
        p0_hand.extend(minors.iter().take(6).cloned());
        p0_hand.extend(
            occs.iter()
                .filter(|id| id.as_str() != "B107")
                .take(6)
                .cloned(),
        );
        let mut p1_hand: Vec<String> = minors.iter().skip(6).take(7).cloned().collect();
        p1_hand.extend(
            occs.iter()
                .filter(|id| id.as_str() != "B107")
                .skip(6)
                .take(7)
                .cloned(),
        );
        let mut game = Game::with_cards_and_hands_with_start_player(
            crate::model::Config::default(),
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .unwrap();
        game.public.players[0].supply.set(Good::Wood, 5);
        game.public.players[0].supply.set(Good::Food, 5);
        // Play B063 itself so the owner has it in play for later Lessons uses.
        // MeetingPlace accepts minor improvements from round 1 (same path as
        // the B067/B033 game tests); the MajorImprovement round space is only
        // revealed in some seeds, so it is not reliably legal here.
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "B063".into(),
            },
        })
        .expect("playing B063 succeeds");
        // Opponent filler so seat 0 acts again with its second worker (same
        // turn-order pattern as the A055 game test).
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("opponent filler succeeds");
        game.public.players[0].supply.set(Good::Grain, 1);
        let food_before = game.public.players[0].supply.get(Good::Food);

        let action = Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B107".into(),
            },
        };
        let mut headless = game.clone();
        headless
            .apply(action.clone())
            .expect("headless B063 declines the optional exchange");
        assert!(!headless.has_pending());
        assert_eq!(
            headless.public.players[0].supply.grain, 1,
            "a decline pays no grain"
        );
        assert_eq!(
            headless.public.players[0].supply.get(Good::Food),
            food_before,
            "a decline receives no food"
        );

        game.apply_with_plans(action, None, None, &crate::harvest::SimpleHarvestDetails)
            .expect("the interactive Lessons play pauses for the printed choice");
        assert!(game.pending.is_some());
        game.resolve_pending_and_resume(PendingResolution::BeforeWorkerExchange { take: false })
            .expect("declining B063 resumes the Lessons play");
        assert_eq!(
            game.state_hash(),
            headless.state_hash(),
            "declined interactive play and the headless default agree"
        );
    }

    #[test]
    fn afterworker_simple_cards_absent_from_two_player_preset() {
        let preset = verified_basic_card_set(2).unwrap();
        for id in [
            "B017", "B047", "B051", "B060", "B063", "B067", "B075", "B133",
        ] {
            assert!(
                preset.definition(id).is_none(),
                "{id} must stay out of the A/B two-player preset"
            );
        }
    }

    #[test]
    fn b067_handcart_grants_grain_per_accumulation_worker_before_bake_bread() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Improvement};

        let mut set = verified_basic_card_set(2).unwrap();
        set.definitions.extend(
            verified_band_b_cards()
                .into_iter()
                .filter(|c| c.id == "B067"),
        );
        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "B067")
            .map(|c| c.id.clone())
            .collect();
        let mut occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        minors.sort();
        occs.sort();
        let mut p0_hand = vec!["B067".to_owned()];
        p0_hand.extend(minors.iter().take(6).cloned());
        p0_hand.extend(occs.iter().take(7).cloned());
        let mut p1_hand = Vec::new();
        p1_hand.extend(minors.iter().skip(6).take(7).cloned());
        p1_hand.extend(occs.iter().skip(7).take(7).cloned());
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config::default(),
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .unwrap();

        game.public.players[0].supply.set(Good::Wood, 1);
        game.public
            .improvement_market
            .retain(|&imp| imp != Improvement::Fireplace2);
        game.public.players[0]
            .improvements
            .push(Improvement::Fireplace2);
        game.public.players[0].supply.set(Good::Grain, 0);

        // Round 1: Seat 0 plays B067 via MeetingPlace and advances cleanly to Round 2.
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "B067".into(),
            },
        })
        .expect("playing B067 succeeds");
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();

        // Round 2: Seat 0 (start player) places 1 worker on an accumulation space (Forest),
        // then takes GrainUtilization and bakes the 1 grain granted by B067.
        if !game
            .public
            .revealed
            .contains(&crate::model::RoundCard::GrainUtilization)
        {
            game.public
                .revealed
                .push(crate::model::RoundCard::GrainUtilization);
        }
        let food_before = game.public.players[0].supply.get(Good::Food);
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![],
                bake: 1,
            },
        })
        .expect("B067 grants 1 grain before baking bread");
        assert_eq!(game.public.players[0].supply.get(Good::Grain), 0);
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_before + 2
        );
    }

    #[test]
    fn b034_reachable_and_requires_no_livestock() {
        let s = set();
        let def = s
            .definition("B034")
            .expect("B034 must be in verified_band_b_cards");
        assert_eq!(def.kind, CardKind::MinorImprovement);
        assert!(def.cost.is_empty());
        assert_eq!(def.points, 0);

        let mut p = Player::new(0, 0);
        assert!(prerequisites_met(&s, def, &p, 1));

        p.pastures.push(crate::model::Pasture {
            id: 1,
            cells: vec![1],
            animal: Some(Animal::Sheep),
            quantity: 1,
        });
        assert!(!prerequisites_met(&s, def, &p, 1));
    }

    #[test]
    fn b034_special_food_awards_bonus_once_when_all_accommodated() {
        use crate::anytime_free_action_ops::SpecialFoodState;

        let mut state = SpecialFoodState::default();
        let mut bp = 0i32;

        // Partial accommodation (e.g. 1 cooked) does not fire and keeps the card armed.
        assert_eq!(state.on_accumulation_livestock_taken(3, 2, &mut bp), 0);
        assert!(!state.triggered);
        assert_eq!(bp, 0);

        // First full accommodation awards bonus points equal to the number of animals taken.
        assert_eq!(state.on_accumulation_livestock_taken(4, 4, &mut bp), 4);
        assert!(state.triggered);
        assert_eq!(bp, 4);

        // Subsequent full accommodations do not fire a second time.
        assert_eq!(state.on_accumulation_livestock_taken(2, 2, &mut bp), 0);
        assert_eq!(bp, 4);
    }

    #[test]
    fn b133_village_peasant_woman_grants_end_scoring_vegetables_by_card_sets() {
        use crate::model::{Improvement, Player};
        use crate::score::score_with_cards;

        let mut set = verified_basic_card_set(2).unwrap();
        set.definitions.extend(
            verified_b_afterworker_simple_cards()
                .into_iter()
                .filter(|c| c.id == "B133"),
        );

        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != "B133")
            .map(|c| c.id.clone())
            .collect();

        let mut p = Player::new(0, 2);
        p.played_cards.push("B133".into());
        // 0 majors, 0 minors, 1 occupation => 0 sets => 0 vegetables (-1 pt)
        assert_eq!(
            score_with_cards(crate::score::ScoringInput::new(&p, 0), &set).categories["vegetables"],
            -1
        );

        // 1 major, 1 minor, 1 occupation (B133) => 1 set => +1 vegetable (+1 pt)
        p.improvements.push(Improvement::Fireplace2);
        p.played_cards.push(minors[0].clone());
        let s1 = score_with_cards(crate::score::ScoringInput::new(&p, 0), &set);
        assert_eq!(s1.categories["vegetables"], 1);

        // 2 majors, 2 minors, 2 occupations => 2 sets => +2 vegetables (+2 pts)
        p.improvements.push(Improvement::Well);
        p.played_cards.push(minors[1].clone());
        p.played_cards.push(occs[0].clone());
        let s2 = score_with_cards(crate::score::ScoringInput::new(&p, 0), &set);
        assert_eq!(s2.categories["vegetables"], 2);
    }

    // ------------------------------------------------------------------
    // B033 暖炉 (Mantlepiece) — contract mirrors data/bga-card-specs/B033.json
    // and data/bga-card-tests/B033.json (B033-normal / B033-boundary /
    // B033-renovation).
    // ------------------------------------------------------------------

    /// Two-player engine game with B033 in seat 0's hand at `round`, a clay
    /// house (the printed prerequisite) and affordable stone.
    fn b033_game_at_round(round: u8) -> crate::model::Game {
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).expect("verified 2-player set");
        let b033 = verified_b_afterworker_simple_cards()
            .into_iter()
            .find(|c| c.id == "B033")
            .expect("B033 must be registered in band B");
        set.definitions.push(b033);

        let mut hand0: Vec<String> = vec!["B033".to_owned()];
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement && hand0.len() < 7 && card.id != "B033" {
                hand0.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand0.len() < 14 {
                hand0.push(card.id.clone());
            }
        }

        let mut hand1: Vec<String> = Vec::new();
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand1.len() < 7 && !hand0.contains(&card.id) {
                hand1.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement
                && hand1.len() < 14
                && !hand0.contains(&card.id)
            {
                hand1.push(card.id.clone());
            }
        }

        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3322,
                additional_action_space_enabled: false,
            },
            set,
            vec![hand0, hand1],
            0,
        )
        .expect("B033 test game");
        game.public.round = round;
        // The printed 「レンガか石の家」 prerequisite: the A/B deal starts in a
        // wooden house, so give seat 0 a clay one. Also fund the stone cost.
        game.public.players[0].house = crate::model::House::Clay;
        game.public.players[0].supply.stone += 3;
        game
    }

    #[test]
    fn b033_definition_matches_spec() {
        let b033 = verified_b_afterworker_simple_cards()
            .into_iter()
            .find(|c| c.id == "B033")
            .expect("B033 must be registered in band B");
        assert_eq!(b033.kind, CardKind::MinorImprovement);
        assert_eq!(b033.cost, vec![(Good::Stone, 1)]);
        assert_eq!(b033.points, -3);
        assert_eq!(b033.post_play, PostPlayDestination::PlayedArea);
        assert!(b033.effects.iter().any(|e| matches!(
            e,
            CardEffect::Prerequisite {
                rule: CardRequirement::HouseIsNot(crate::model::House::Wood)
            }
        )));
        assert!(b033.effects.iter().any(|e| matches!(
            e,
            CardEffect::OnPlayGainPerRemainingRound {
                amount: 0,
                bonus_points: 1,
                ..
            }
        )));
        assert!(b033.effects.iter().any(|e| matches!(
            e,
            CardEffect::Passive {
                rule: crate::cards::PassiveRule::ForbidRenovation
            }
        )));
        // B033 stays out of verified_basic_card_set(2) so baseline preset
        // hashes stay stable (the A033 precedent).
        let mut preset = verified_basic_card_set(2).expect("verified basic preset");
        assert!(preset.definition("B033").is_none());
        preset.definitions.push(b033);
        assert!(
            preset.validate(2).is_ok(),
            "B033 must pass CardSet::validate inside a full card pool"
        );
    }

    #[test]
    fn b033_prerequisite_requires_clay_or_stone_house() {
        let set = CardSet {
            definitions: verified_b_afterworker_simple_cards(),
        };
        let b033 = set.definition("B033").expect("B033");
        // Wooden house: the printed 「レンガか石の家」 prerequisite blocks play.
        let mut p = Player::new(0, 0);
        p.supply.stone = 1;
        assert!(!prerequisites_met(&set, b033, &p, 9));
        // Clay and stone houses both satisfy it.
        p.house = crate::model::House::Clay;
        assert!(prerequisites_met(&set, b033, &p, 9));
        p.house = crate::model::House::Stone;
        assert!(prerequisites_met(&set, b033, &p, 9));
        // The canonical play validator agrees; the stone cost is funded so the
        // house material is the only varying condition.
        assert!(!can_play(&set, b033, &Player::new(0, 0), 9, 0));
        let mut clay = Player::new(0, 0);
        clay.supply.stone = 1;
        clay.house = crate::model::House::Clay;
        assert!(can_play(&set, b033, &clay, 9, 0));
    }

    #[test]
    fn b033_grants_bonus_points_per_remaining_round() {
        use crate::engine::{Action, Detail};

        // data/bga-card-tests/B033.json: B033-normal (remaining 4 -> +4) and
        // B033-boundary (remaining 0 -> +0); +1 bonus point per complete round
        // not yet started (14 - round), the shared A033 mechanism.
        for (round, expected_vp) in [(10u8, 4i32), (13, 1), (14, 0)] {
            let mut game = b033_game_at_round(round);
            let stone_before = game.public.players[0].supply.stone;
            let score_before = crate::score::score(&game.public.players[0]).total;

            game.apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "B033".to_owned(),
                },
            })
            .unwrap_or_else(|e| panic!("B033 play at round {round} failed: {e}"));

            let p0 = &game.public.players[0];
            assert!(p0.played_cards.iter().any(|id| id == "B033"));
            // Cost paid, and the amount-0 resource half grants nothing.
            assert_eq!(p0.supply.stone, stone_before - 1);
            assert_eq!(
                p0.bonus_points, expected_vp,
                "round {round} bonus_points mismatch"
            );
            let score_after = crate::score::score(p0);
            assert_eq!(
                score_after.categories.get("bonus_points"),
                Some(&expected_vp)
            );
            // Printed -3 (card_points) plus the remaining-rounds bonus.
            assert_eq!(
                score_after.total,
                score_before - 3 + expected_vp,
                "round {round} total score delta mismatch"
            );
        }
    }

    #[test]
    fn b033_renovation_allowed_before_play_and_forbidden_after() {
        use crate::engine::{Action, Detail};

        let mut game = b033_game_at_round(10);
        // Fund a clay -> stone renovation (stone per room + reed).
        game.public.players[0].supply.stone += 10;
        game.public.players[0].supply.reed += 5;
        // Reveal HouseRedevelopment so the renovation space is on the board.
        let redevelopment = crate::model::RoundCard::HouseRedevelopment;
        if !game.public.revealed.contains(&redevelopment) {
            if let Some(pos) = game
                .hidden_round_deck
                .iter()
                .position(|&c| c == redevelopment)
            {
                let displaced = game.public.revealed[0];
                game.public.revealed[0] = redevelopment;
                game.hidden_round_deck[pos] = displaced;
            }
        }

        // できる場合: before playing B033, renovating is legal.
        assert!(
            game.legal_spaces().contains(&Space::HouseRedevelopment),
            "renovation must be possible before B033 is played"
        );

        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "B033".to_owned(),
            },
        })
        .expect("B033 play");
        assert!(game.public.players[0].renovation_forbidden);

        // できない場合: after playing B033, HouseRedevelopment leaves the legal
        // spaces and the Renovate action is rejected (B033-renovation contract:
        // renovation_allowed = false).
        game.public.active_player = 0;
        assert!(
            !game.legal_spaces().contains(&Space::HouseRedevelopment),
            "HouseRedevelopment must be excluded once B033 forbids renovation"
        );
        let err = game
            .apply(Action {
                space: Space::HouseRedevelopment,
                detail: Detail::Renovate {
                    bonus_improvement: None,
                    instant_bake: 0,
                    pastures: vec![],
                },
            })
            .expect_err("renovation must be forbidden after B033");
        assert!(
            err.contains("renovat") || err.contains("legal") || err.contains("forbid"),
            "unexpected error: {err}"
        );
        assert_eq!(game.public.players[0].house, crate::model::House::Clay);
    }

    fn extra_plow_test_game(card_id: &str) -> crate::model::Game {
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).expect("verified 2-player set");
        let defn = verified_b_afterworker_simple_cards()
            .into_iter()
            .find(|c| c.id == card_id)
            .unwrap_or_else(|| panic!("{card_id} must be registered in band B"));
        set.definitions.push(defn);

        let mut hand0: Vec<String> = vec![card_id.to_owned()];
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand0.len() < 7 && card.id != card_id {
                hand0.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement && hand0.len() < 14 {
                hand0.push(card.id.clone());
            }
        }
        let mut hand1: Vec<String> = Vec::new();
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand1.len() < 7 && !hand0.contains(&card.id) {
                hand1.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement
                && hand1.len() < 14
                && !hand0.contains(&card.id)
            {
                hand1.push(card.id.clone());
            }
        }

        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            set,
            vec![hand0, hand1],
            0,
        )
        .expect("extra-plow test game setup")
    }

    fn field_count(game: &crate::model::Game, player: usize) -> usize {
        game.public.players[player]
            .farm
            .iter()
            .filter(|c| matches!(c.tile, crate::model::Tile::Field { .. }))
            .count()
    }

    #[test]
    fn b090_definition_is_farmland_extra_plow_gated_on_grain_seeds() {
        let set = CardSet {
            definitions: verified_b_afterworker_simple_cards(),
        };
        let card = set.definition("B090").expect("B090");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::PlowField {
                trigger: crate::cards::PlowFieldTrigger::AfterWorkerSpacesIfUsed {
                    spaces,
                    required_space: Space::GrainSeeds,
                },
                amount: 1,
                optional: true,
                once_per_game: false,
                cost: None,
            } if spaces == &vec![Space::Farmland]
        )));
    }

    #[test]
    fn b090_plows_extra_on_farmland_only_when_grain_seeds_occupied() {
        use crate::engine::{Action, Detail};
        use crate::pending::{PendingKind, PendingResolution, Transition};

        // Grain Seeds occupied by the opponent earlier this round: using
        // Farmland offers the B090 extra-field plow decision.
        let mut game = extra_plow_test_game("B090");
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B090".into(),
            },
        })
        .expect("play B090");
        game.apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .expect("opponent occupies Grain Seeds");
        let tr = game
            .apply_with_decisions(Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 1 },
            })
            .expect("farmland with Grain Seeds occupied");
        match &tr {
            Transition::Paused(p) => match &p.kind {
                PendingKind::PlowFields {
                    source_card,
                    amount,
                    ..
                } => {
                    assert_eq!(source_card, "B090");
                    assert_eq!(*amount, 1);
                }
                other => panic!("expected PlowFields pending, got {other:?}"),
            },
            other => panic!("expected Paused for B090 extra plow, got {other:?}"),
        }
        game.resolve_pending_and_resume(PendingResolution::PlowFields {
            site_indices: vec![0],
        })
        .expect("resolve B090 extra plow");
        assert_eq!(
            field_count(&game, 0),
            2,
            "Farmland base plow plus B090 additional field"
        );

        // Grain Seeds free: Farmland completes with no extra-plow offer.
        let mut game = extra_plow_test_game("B090");
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B090".into(),
            },
        })
        .expect("play B090");
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("opponent passes on Day Laborer");
        let tr = game
            .apply_with_decisions(Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 1 },
            })
            .expect("farmland with Grain Seeds free");
        assert!(
            matches!(tr, Transition::Completed),
            "no B090 extra plow while Grain Seeds is free, got {tr:?}"
        );
        assert_eq!(field_count(&game, 0), 1, "only the Farmland base plow");
    }

    #[test]
    fn b091_plows_extra_on_day_laborer_but_not_forest() {
        use crate::engine::{Action, Detail};
        use crate::pending::{PendingKind, PendingResolution, Transition};

        let set = CardSet {
            definitions: verified_b_afterworker_simple_cards(),
        };
        let card = set.definition("B091").expect("B091");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::PlowField {
                trigger: crate::cards::PlowFieldTrigger::AfterWorkerSpaces { spaces },
                amount: 1,
                optional: true,
                once_per_game: false,
                cost: None,
            } if spaces == &vec![Space::DayLaborer]
        )));

        let mut game = extra_plow_test_game("B091");
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B091".into(),
            },
        })
        .expect("play B091");
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .expect("opponent takes Clay Pit");
        let tr = game
            .apply_with_decisions(Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            })
            .expect("day laborer");
        match &tr {
            Transition::Paused(p) => match &p.kind {
                PendingKind::PlowFields {
                    source_card,
                    amount,
                    ..
                } => {
                    assert_eq!(source_card, "B091");
                    assert_eq!(*amount, 1);
                }
                other => panic!("expected PlowFields pending, got {other:?}"),
            },
            other => panic!("expected Paused for B091 extra plow, got {other:?}"),
        }
        game.resolve_pending_and_resume(PendingResolution::PlowFields {
            site_indices: vec![0],
        })
        .expect("resolve B091 extra plow");
        assert_eq!(field_count(&game, 0), 1);

        // A non-Day-Laborer space does not trigger the extra plow.
        let mut game = extra_plow_test_game("B091");
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B091".into(),
            },
        })
        .expect("play B091");
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .expect("opponent takes Clay Pit");
        let tr = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("forest");
        assert!(matches!(tr, Transition::Completed));
        assert_eq!(field_count(&game, 0), 0);
    }

    #[test]
    fn b109_paper_maker_offers_wood_for_food_per_existing_occupation() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};
        let mut set = verified_basic_card_set(2).unwrap();
        let b109 = verified_b_afterworker_simple_cards()
            .into_iter()
            .find(|c| c.id == "B109")
            .unwrap();
        let replace_idx = set
            .definitions
            .iter()
            .position(|c| c.kind == CardKind::Occupation)
            .unwrap();
        set.definitions[replace_idx] = b109;
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != "B109")
            .map(|c| c.id.clone())
            .collect();
        let occ1 = occs[0].clone();
        let mut p0_hand = Vec::new();
        p0_hand.extend(minors.iter().take(7).cloned());
        p0_hand.push("B109".to_owned());
        p0_hand.extend(occs.iter().take(6).cloned());
        let mut p1_hand = Vec::new();
        p1_hand.extend(minors.iter().skip(7).take(7).cloned());
        p1_hand.extend(occs.iter().skip(6).take(7).cloned());
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config::default(),
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .unwrap();
        game.public.players[0].supply.set(Good::Food, 5);
        game.public.players[0].supply.set(Good::Wood, 1);
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B109".into(),
            },
        })
        .expect("playing B109 as 1st occupation succeeds");
        assert!(game.pending.is_none());
        // Finish round 1
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();
        // Round 2: play 2nd occupation -> B109 pauses for 1 wood -> 1 food
        let food_before = game.public.players[0].supply.get(Good::Food);
        let wood_before = game.public.players[0].supply.get(Good::Wood);
        let action = Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation { card_id: occ1 },
        };
        let mut headless = game.clone();
        headless
            .apply(action.clone())
            .expect("headless B109 declines");
        assert!(!headless.has_pending());
        assert_eq!(headless.public.players[0].supply.wood, wood_before);

        game.apply_with_plans(action, None, None, &crate::harvest::SimpleHarvestDetails)
            .expect("2nd occupation triggers B109 pending decision");
        let mut declined = game.clone();
        declined
            .resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
                payload: serde_json::json!({ "confirmed": false }),
            })
            .expect("decline B109 through the real engine");
        assert_eq!(declined.state_hash(), headless.state_hash());
        assert!(game.pending.is_some());
        let pending = game.pending.clone().unwrap();
        crate::card_events::apply_after_worker_optional_decision(
            &pending,
            &mut game.public.players[0],
            &mut game.delayed_well,
            &mut game.public.well_food_schedule,
            None,
            game.public.round,
            true,
        )
        .expect("confirming B109 succeeds");
        assert_eq!(
            game.public.players[0].supply.get(Good::Wood),
            wood_before - 1
        );
        assert_eq!(game.public.players[0].supply.get(Good::Food), food_before);
    }

    fn b056_after_worker_dispatch(
        space: Space,
        revealed: &[crate::model::RoundCard],
        round: u8,
    ) -> Player {
        use crate::card_events::dispatch_after_worker_with_previous;
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("B056".to_owned());
        let mut cards = crate::cards::CardState::default();
        let mut market = Vec::new();
        let mut well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let used: std::collections::BTreeSet<Space> = std::collections::BTreeSet::new();
        let mut accumulations: BTreeMap<Space, u32> = BTreeMap::new();
        let animal_accumulations: BTreeMap<Space, u32> = BTreeMap::new();
        let mut budget = 64u32;
        let mut uses: BTreeMap<String, u32> = BTreeMap::new();
        let mut uses_game: BTreeMap<String, u32> = BTreeMap::new();
        let limits: BTreeMap<String, u32> = BTreeMap::new();
        let mut pending = None;
        let mut well_schedule: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let _transition = dispatch_after_worker_with_previous(
            &set,
            0,
            space,
            None,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            round,
            0,
            &used,
            &mut accumulations,
            &animal_accumulations,
            &mut budget,
            &mut uses,
            &mut uses_game,
            &limits,
            &mut pending,
            false,
            &mut well_schedule,
            None,
            None,
            None,
            0,
            revealed.to_vec(),
        )
        .expect("after-worker dispatch resolves");
        players.remove(0)
    }

    /// Definition shape: minor improvement, no cost, 0 points, the
    /// WorkerOnSpace(Fishing) play prerequisite, the three fixed gains and
    /// the dynamic round-1 row.
    #[test]
    fn b056_definition_shape_matches_the_printed_card() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let card = set.definition("B056").expect("B056 defined");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty(), "no printed cost");
        assert_eq!(card.points, 0);
        assert!(matches!(
            card.effects.first(),
            Some(CardEffect::Prerequisite {
                rule: CardRequirement::WorkerOnSpace(Space::Fishing)
            })
        ));
        let fixed: Vec<(Space, Good, u32)> = card
            .effects
            .iter()
            .filter_map(|effect| match effect {
                CardEffect::AfterWorkerGain {
                    space,
                    good,
                    amount,
                } => Some((*space, *good, *amount)),
                _ => None,
            })
            .collect();
        assert_eq!(
            fixed,
            vec![
                (Space::Forest, Good::Food, 1),
                (Space::ClayPit, Good::Food, 1),
                (Space::ReedBank, Good::Food, 1),
            ]
        );
        let Some(CardEffect::AfterWorkerGainIfRevealedInRounds { rounds, .. }) =
            card.effects.last()
        else {
            panic!("B056 must end with the dynamic round-1 row");
        };
        assert_eq!(rounds.as_slice(), [1u8], "only the round-1 slot");
    }

    /// Each of the three fixed spaces above Fishing pays exactly 1 food.
    #[test]
    fn b056_forest_clay_pit_reed_bank_pay_one_food() {
        for space in [Space::Forest, Space::ClayPit, Space::ReedBank] {
            let p = b056_after_worker_dispatch(space, &[], 1);
            assert_eq!(p.supply.food, 1, "{space:?} pays the printed food");
            assert_eq!(p.supply.wood, 0, "{space:?} leaks nothing else");
            assert_eq!(p.supply.clay, 0, "{space:?} leaks nothing else");
            assert_eq!(p.supply.reed, 0, "{space:?} leaks nothing else");
            assert_eq!(p.supply.grain, 0, "{space:?} leaks nothing else");
        }
    }

    /// Fishing itself is NOT above Fishing, and neither Day Laborer nor the
    /// Meeting Place belongs to the four target spaces.
    #[test]
    fn b056_non_target_spaces_pay_nothing() {
        for space in [Space::Fishing, Space::DayLaborer, Space::MeetingPlace] {
            let p = b056_after_worker_dispatch(space, &[], 1);
            assert_eq!(p.supply.food, 0, "{space:?} pays nothing");
        }
    }

    /// Play prerequisite: one own family member on Fishing. Without board
    /// context a standalone helper cannot certify the requirement (fail
    /// closed), mirroring E029's Day Laborer prerequisite.
    #[test]
    fn b056_requires_an_own_worker_on_fishing() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let card = set.definition("B056").unwrap();
        let owner = Player::new(0, 0);
        let mut fishing_used: std::collections::BTreeSet<Space> = std::collections::BTreeSet::new();
        fishing_used.insert(Space::Fishing);
        assert!(super::super::super::can_play_in_context(
            &set,
            card,
            &owner,
            super::super::super::CardPlayContext::with_worker_spaces(1, Some(&fishing_used)),
            0,
        ));
        let empty: std::collections::BTreeSet<Space> = std::collections::BTreeSet::new();
        assert!(!super::super::super::can_play_in_context(
            &set,
            card,
            &owner,
            super::super::super::CardPlayContext::with_worker_spaces(1, Some(&empty)),
            0,
        ));
        assert!(!super::super::super::can_play_in_context(
            &set,
            card,
            &owner,
            super::super::super::CardPlayContext::without_board(1),
            0,
        ));
    }

    /// The fourth space above Fishing is the round-1 slot card: it pays in
    /// round 1, its identity persists into later rounds (D144's round-4
    /// reading), and the other stage-1 cards never pay.
    #[test]
    fn b056_round1_card_pays_and_other_stage1_cards_do_not() {
        let revealed = [
            crate::model::RoundCard::Fencing,
            crate::model::RoundCard::GrainUtilization,
            crate::model::RoundCard::SheepMarket,
            crate::model::RoundCard::MajorImprovement,
        ];
        let p = b056_after_worker_dispatch(Space::Fencing, &revealed, 1);
        assert_eq!(p.supply.food, 1, "round-1 card food");
        let p = b056_after_worker_dispatch(Space::Fencing, &revealed, 5);
        assert_eq!(p.supply.food, 1, "round-1 card keeps paying");
        for space in [
            Space::GrainUtilization,
            Space::SheepMarket,
            Space::MajorImprovement,
        ] {
            let p = b056_after_worker_dispatch(space, &revealed, 1);
            assert_eq!(p.supply.food, 0, "{space:?} is not the round-1 card");
        }
    }

    /// A dispatch path without a reveal list must not guess the round-1
    /// card: the dynamic row stays silent (fail closed).
    #[test]
    fn b056_without_a_revealed_list_the_round1_row_stays_silent() {
        let p = b056_after_worker_dispatch(Space::Fencing, &[], 1);
        assert_eq!(p.supply.food, 0);
    }

    #[test]
    fn b163_pastor_grants_resources_only_when_sole_two_room_player() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Tile};
        let mut set = verified_basic_card_set(2).unwrap();
        let b163 = verified_band_b_cards()
            .into_iter()
            .find(|c| c.id == "B163")
            .unwrap();
        let replace_idx = set
            .definitions
            .iter()
            .position(|c| c.kind == CardKind::Occupation)
            .unwrap();
        set.definitions[replace_idx] = b163;
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != "B163")
            .map(|c| c.id.clone())
            .collect();
        let mut p0_hand = Vec::new();
        p0_hand.extend(minors.iter().take(7).cloned());
        p0_hand.push("B163".to_owned());
        p0_hand.extend(occs.iter().take(6).cloned());
        let mut p1_hand = Vec::new();
        p1_hand.extend(minors.iter().skip(7).take(7).cloned());
        p1_hand.extend(occs.iter().skip(6).take(7).cloned());

        // Case 1: opponent has 3 rooms, owner has 2 rooms -> triggers
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config::default(),
            set.clone(),
            vec![p0_hand.clone(), p1_hand.clone()],
            0,
        )
        .unwrap();
        game.public.players[1].farm[1].tile = Tile::Room;
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B163".into(),
            },
        })
        .expect("playing B163 succeeds");
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 3);
        assert_eq!(game.public.players[0].supply.get(Good::Clay), 2);
        assert_eq!(game.public.players[0].supply.get(Good::Reed), 1);
        assert_eq!(game.public.players[0].supply.get(Good::Stone), 1);

        // Case 2: both players have 2 rooms -> does not trigger
        let mut game2 = Game::with_cards_and_hands_with_start_player(
            Config::default(),
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .unwrap();
        game2
            .apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "B163".into(),
                },
            })
            .expect("playing B163 succeeds without bonus");
        assert_eq!(game2.public.players[0].supply.get(Good::Wood), 0);
        assert_eq!(game2.public.players[0].supply.get(Good::Clay), 0);
        assert_eq!(game2.public.players[0].supply.get(Good::Reed), 0);
        assert_eq!(game2.public.players[0].supply.get(Good::Stone), 0);
    }
}

/// B091 鋤手助手 (Assistant Tiller) decline / no-site lib tests, rebuilt from
/// PR #1805. The definition shape, the free accept path and the
/// non-Day-Laborer boundary are already proven by
/// `b091_plows_extra_on_day_laborer_but_not_forest` (the PR's duplicates of
/// those were dropped during the rebuild), so only the cases main lacks are
/// kept here: the same shared PlowField pending route as A091, with no cost,
/// exercised through the engine's after-worker dispatch and the typed
/// pending resolution (decline / no legal site).
#[cfg(test)]
mod b091_assistant_tiller_tests {
    use super::super::super::*;
    use crate::card_events::dispatch_after_worker_with_previous;
    use crate::model::{Config, Game};
    use crate::pending::{PendingDecision, PendingResolution};
    use std::collections::BTreeMap;

    fn b091_dispatch(
        space: Space,
        owner_food: u32,
        prepare: impl FnOnce(&mut Player),
    ) -> (Player, Option<PendingDecision>) {
        // B091 is registered in `verified_b_afterworker_simple_cards` (the
        // set `b091_plows_extra_on_day_laborer_but_not_forest` already
        // uses), not in `verified_band_b_cards`; a dispatch set without the
        // card can never offer its plow.
        let set = CardSet {
            definitions: verified_b_afterworker_simple_cards(),
        };
        let mut players = vec![Player::new(0, owner_food)];
        prepare(&mut players[0]);
        players[0].played_cards.push("B091".to_owned());
        let mut cards = crate::cards::CardState::default();
        let mut market = Vec::new();
        let mut well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let used = std::collections::BTreeSet::new();
        let mut accumulations: BTreeMap<Space, u32> = BTreeMap::new();
        let animal_accumulations: BTreeMap<Space, u32> = BTreeMap::new();
        let mut budget = 64u32;
        let mut uses: BTreeMap<String, u32> = BTreeMap::new();
        let mut uses_game: BTreeMap<String, u32> = BTreeMap::new();
        let limits: BTreeMap<String, u32> = BTreeMap::new();
        let mut pending = None;
        let mut well_schedule: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        dispatch_after_worker_with_previous(
            &set,
            0,
            space,
            None,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            1,
            0,
            &used,
            &mut accumulations,
            &animal_accumulations,
            &mut budget,
            &mut uses,
            &mut uses_game,
            &limits,
            &mut pending,
            false,
            &mut well_schedule,
            None,
            None,
            None,
            0,
            vec![],
        )
        .expect("after-worker dispatch resolves");
        (players.remove(0), pending)
    }

    /// Resolves `decision` on a fresh two-player game whose player 0 owns the
    /// card, with the state hash stamped so the typed resolution accepts it.
    fn resolve_on_game(
        p: Player,
        mut decision: PendingDecision,
        resolution: PendingResolution,
    ) -> Player {
        let mut game = Game::new(Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        });
        game.public.players[0] = p;
        decision.state_hash_before = game.state_hash();
        game.pending = Some(decision);
        game.resolve_pending(resolution)
            .expect("the typed resolution applies");
        game.public.players.remove(0)
    }

    /// Declining the offered free plow changes nothing: no extra field.
    #[test]
    fn b091_decline_plows_nothing() {
        let (p, pending) = b091_dispatch(Space::DayLaborer, 5, |_| {});
        let decision = pending.expect("B091 offers the free plow on Day Laborer");
        let fields_before = p.fields();
        let owner = resolve_on_game(
            p,
            decision,
            PendingResolution::PlowFields {
                site_indices: vec![],
            },
        );
        assert_eq!(owner.fields(), fields_before, "no extra field");
        assert_eq!(owner.supply.food, 5, "nothing is charged either way");
    }

    /// A farm without a legal plow site offers nothing.
    #[test]
    fn b091_without_a_legal_field_site_no_offer() {
        let (p, pending) = b091_dispatch(Space::DayLaborer, 5, |player| {
            for cell in player.farm.iter_mut() {
                cell.tile = Tile::Room;
            }
        });
        assert!(pending.is_none(), "no legal plow site means no offer");
        assert_eq!(p.fields(), 0);
    }
}

/// B002 小牧場 (Mini Pasture) scenarios against the printed card text
/// (`data/bga-card-base-ledger.csv`, B002 row) and `data/bga-card-specs/
/// B002.json`: pay 2 food, immediately fence one empty farmyard cell into a
/// pasture for free (touching an existing pasture when one exists), then
/// pass the card to the left neighbour. Covers the required classes:
/// trigger met, trigger not met, placement scope boundaries, cost payment,
/// and timing before/after the play. The full-game fixtures mirror
/// `tests/b002_mini_pasture.rs`, rebuilt inside `src/` because `tests/` is
/// a protected path for this change.
#[cfg(test)]
mod b002_scenario_tests {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::{Action, Detail};
    use crate::model::{pasture_border, Config, Game, Pasture, Space, Tile};

    /// `players`-seat game with `B002` in seat 0's hand (7 minors + 7
    /// occupations everywhere), seat 0 starting the round.
    fn b002_game(players: usize) -> Game {
        let config = Config {
            players,
            seed: 0x0B02,
            ..Config::default()
        };
        let set = card_set_for_game(players, true);
        let mut hands = vec![vec![]; players];
        hands[0].push("B002".to_owned());
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut choices = set
                .definitions
                .iter()
                .filter(|def| def.kind == kind && def.id != "B002");
            for (seat, hand) in hands.iter_mut().enumerate() {
                let count = if seat == 0 && kind == CardKind::MinorImprovement {
                    6
                } else {
                    7
                };
                hand.extend(choices.by_ref().take(count).map(|def| def.id.clone()));
            }
        }
        Game::with_cards_and_hands_with_start_player(config, set, hands, 0)
            .expect("B002 scenario fixture")
    }

    fn play_b002(game: &mut Game) -> Result<(), String> {
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "B002".to_owned(),
            },
        })
    }

    /// Trigger met: exactly two food buys the play, the free one-cell
    /// pasture appears inside the same action on the first legal farm cell,
    /// no wood is spent, only the owner is fenced in, and the card lands in
    /// the left neighbour's hand instead of the owner's played area.
    #[test]
    fn b002_scenario_trigger_met_builds_one_free_cell_and_passes_left() {
        for players in 2..=4 {
            let mut game = b002_game(players);
            game.public.players[0].supply.food = 2;
            game.public.players[0].supply.wood = 7;
            assert!(
                game.public.players[0].pastures.is_empty(),
                "no pasture before the play"
            );
            assert!(
                game.cards.hands[0].iter().any(|id| id == "B002"),
                "the owner starts with the card"
            );

            play_b002(&mut game).expect("B002 plays with exactly two food");

            let owner = &game.public.players[0];
            assert_eq!(owner.pastures.len(), 1, "one pasture, immediately");
            assert_eq!(
                owner.pastures[0].cells,
                vec![1],
                "first legal cell in farm order (cell 0 is the starting room)"
            );
            assert_eq!(owner.fences.len(), 4, "one cell needs four segments");
            assert_eq!(owner.supply.food, 0, "the printed cost of 2 food is paid");
            assert_eq!(owner.supply.wood, 7, "the printed fence costs no wood");
            assert!(
                !owner.played_cards.iter().any(|id| id == "B002"),
                "pass left: not kept in the owner's played area"
            );
            assert!(
                !game.cards.hands[0].iter().any(|id| id == "B002"),
                "the card leaves the owner's hand"
            );
            assert!(
                game.cards.hands[1].iter().any(|id| id == "B002"),
                "the left neighbour receives the card"
            );
            assert_eq!(game.public.active_player, 1, "the turn passes on");
            for player in game.public.players.iter().skip(1) {
                assert!(player.pastures.is_empty(), "other players gain no pasture");
            }
            game.validate().expect("state stays valid");
        }
    }

    /// Scope boundary (trigger not met): empty cells exist, but none of
    /// them touches the owner's pasture, so the free build is a no-op while
    /// the play itself, its cost and the pass-left still happen.
    #[test]
    fn b002_scenario_existing_pasture_without_adjacent_empty_cell_builds_nothing() {
        let mut game = b002_game(2);
        game.public.players[0].supply.food = 2;
        {
            let player = &mut game.public.players[0];
            // Pasture on cell 1: its neighbours 0 (starting room), 2 and 6
            // are used, while non-adjacent empty cells remain on the farm.
            player.farm[1].tile = Tile::Pasture { id: 1 };
            player.pastures.push(Pasture {
                id: 1,
                cells: vec![1],
                animal: None,
                quantity: 0,
            });
            player.fences = pasture_border(&[1]);
            // Fields on 2, 6 and 7 close both adjacency neighbours and stay
            // one connected field component (7 links 2 and 6).
            for cell in [2, 6, 7] {
                player.farm[cell].tile = Tile::Field {
                    crop: None,
                    remaining: 0,
                };
            }
            assert!(
                matches!(player.farm[3].tile, Tile::Empty),
                "a non-adjacent empty cell proves the scope boundary"
            );
        }
        game.validate()
            .expect("the crafted pre-state is a valid farm");

        play_b002(&mut game).expect("the play succeeds without a legal cell");

        let owner = &game.public.players[0];
        assert_eq!(owner.pastures.len(), 1, "no second pasture is built");
        assert_eq!(owner.supply.food, 0, "the printed cost is still paid");
        assert!(
            game.cards.hands[1].iter().any(|id| id == "B002"),
            "the card still passes left"
        );
        game.validate().expect("state stays valid");
    }

    /// Scope boundary (trigger not met): the only empty farmyard space
    /// carries an unfenced stable, which the free build may not fence in,
    /// so no pasture appears although the play and its cost still resolve.
    #[test]
    fn b002_scenario_stable_on_the_only_empty_space_blocks_the_free_build() {
        let mut game = b002_game(2);
        game.public.players[0].supply.food = 2;
        {
            let player = &mut game.public.players[0];
            for (index, cell) in player.farm.iter_mut().enumerate() {
                if index == 14 {
                    cell.tile = Tile::Empty;
                    cell.stable = true;
                } else if matches!(cell.tile, Tile::Empty) {
                    cell.tile = Tile::Field {
                        crop: None,
                        remaining: 0,
                    };
                }
            }
            assert!(
                matches!(player.farm[14].tile, Tile::Empty) && player.farm[14].stable,
                "the last space holds only a stable"
            );
        }
        game.validate()
            .expect("the crafted pre-state is a valid farm");

        play_b002(&mut game).expect("the play succeeds without a fenceable space");

        let owner = &game.public.players[0];
        assert!(owner.pastures.is_empty(), "a stable space is out of scope");
        assert_eq!(owner.fences.len(), 0, "no fence segment is placed");
        assert_eq!(owner.supply.food, 0, "the printed cost is still paid");
        game.validate().expect("state stays valid");
    }

    /// Cost boundary: one food cannot pay the printed cost of two, the
    /// rejected play changes nothing (no substitute goods are accepted),
    /// and exactly two food then cross the boundary and fire the effect.
    #[test]
    fn b002_scenario_cost_boundary_rejects_one_food_then_accepts_exactly_two() {
        let mut game = b002_game(2);
        game.public.players[0].supply.food = 1;
        game.public.players[0].supply.wood = 9;
        game.public.players[0].supply.clay = 9;
        game.public.players[0].supply.reed = 9;

        assert!(
            play_b002(&mut game).is_err(),
            "one food cannot pay the 2-food cost"
        );
        {
            let owner = &game.public.players[0];
            assert!(owner.pastures.is_empty(), "no pasture after the rejection");
            assert_eq!(owner.supply.food, 1, "nothing was paid");
            assert_eq!(owner.supply.wood, 9, "wood never substitutes for food");
            assert_eq!(owner.supply.clay, 9, "clay never substitutes for food");
            assert_eq!(owner.supply.reed, 9, "reed never substitutes for food");
            assert!(
                !owner.played_cards.iter().any(|id| id == "B002"),
                "the card stays unplayed"
            );
            assert!(
                game.cards.hands[0].iter().any(|id| id == "B002"),
                "the card stays in the owner's hand"
            );
            assert!(
                !game.cards.hands[1].iter().any(|id| id == "B002"),
                "the card is not passed on a rejected play"
            );
        }
        assert_eq!(
            game.public.active_player, 0,
            "the rejected action is a no-op"
        );
        assert_eq!(game.public.workers_placed[0], 0, "no worker was placed");

        game.public.players[0].supply.food = 2;
        play_b002(&mut game).expect("exactly two food pays the cost");

        let owner = &game.public.players[0];
        assert_eq!(owner.supply.food, 0, "both food are paid");
        assert_eq!(owner.pastures.len(), 1, "the effect follows the payment");
        game.validate().expect("state stays valid");
    }

    /// Timing: nothing happens while the card merely sits in hand; the
    /// pasture exists immediately inside the play action (not deferred to
    /// the round end); a later action by the other player does not fire it
    /// again, and the owner can no longer replay the passed card.
    #[test]
    fn b002_scenario_effect_is_immediate_once_per_play_and_absent_before_play() {
        let mut game = b002_game(2);
        game.public.players[0].supply.food = 4;

        assert!(
            game.public.players[0].pastures.is_empty(),
            "holding the card builds nothing"
        );
        assert_eq!(
            game.public.players[0].fences.len(),
            0,
            "holding the card fences nothing"
        );

        play_b002(&mut game).expect("B002 plays");
        assert_eq!(
            game.public.players[0].pastures.len(),
            1,
            "the pasture exists within the same action"
        );
        assert_eq!(
            game.public.players[0].supply.food, 2,
            "two food are paid at once"
        );
        assert!(
            game.cards.hands[1].iter().any(|id| id == "B002"),
            "the pass-left happens in the same action"
        );

        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("the other player's action");
        assert_eq!(
            game.public.players[0].pastures.len(),
            1,
            "a later action does not fire B002 again"
        );
        assert_eq!(
            game.public.players[0].fences.len(),
            4,
            "no extra fence segments appear later"
        );
        assert_eq!(
            game.public.players[0].supply.food, 2,
            "no second payment happens later"
        );
        assert!(
            !game.cards.hands[0].iter().any(|id| id == "B002"),
            "the owner no longer holds the card to replay"
        );
        game.validate().expect("state stays valid");
    }
}

/// B103 畑の取引人 (Field Merchant): on-play wood/reed gain and the owner-side
/// decline compensation (Meeting Place -> 1 food, Major Improvement -> 1 vegetable).
#[cfg(test)]
mod b103_field_merchant_tests {
    use super::super::super::*;
    use crate::card_special_ops::{register_played_card_special_ops, DeclineImprovementGrantRule};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Player, Space};

    fn b103_set() -> CardSet {
        CardSet {
            definitions: verified_band_b_cards(),
        }
    }

    #[test]
    fn b103_definition_is_occupation_with_on_play_wood_and_reed() {
        let set = b103_set();
        let card = set.definition("B103").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(
            card.effects,
            vec![
                CardEffect::OnPlayGain {
                    good: Good::Wood,
                    amount: 1,
                },
                CardEffect::OnPlayGain {
                    good: Good::Reed,
                    amount: 1,
                },
            ]
        );
    }

    #[test]
    fn b103_play_grants_one_wood_and_one_reed() {
        let set = b103_set();
        let mut p = Player::new(0, 0);
        let mut hand = vec!["B103".to_owned()];
        let r = play(&set, &mut hand, &mut p, "B103", CardKind::Occupation, 0, 0);
        r.unwrap();
        assert_eq!(p.supply.wood, 1);
        assert_eq!(p.supply.reed, 1);
        assert_eq!(p.played_cards, vec!["B103"]);
    }

    #[test]
    fn b103_registration_is_idempotent_and_matches_field_merchant_rule() {
        let mut p = Player::new(0, 0);
        register_played_card_special_ops(&mut p, "B103");
        register_played_card_special_ops(&mut p, "B103");
        assert_eq!(
            p.special_ops.decline_improvement_grants,
            vec![DeclineImprovementGrantRule::field_merchant_b103()]
        );
    }

    fn b103_game(with_rule: bool) -> Game {
        // Card-enabled game: the cardless legacy mode accumulates 1 food on
        // the Meeting Place at every round start, so a Meeting Place action
        // pays that bonus even without the B103 rule and masks the decline
        // compensation under test (CI diagnosis on #2691).
        let mut game = Game::with_cards(
            Config {
                seed: 7,
                additional_action_space_enabled: false,
                players: 2,
            },
            crate::cards::card_set_for_game(2, true),
        )
        .expect("card-enabled 2-player game");
        if with_rule {
            // The engine decline grant is gated on the played-card fact, not
            // the registered rule alone: `special_ops` is excluded from the
            // LOG_VERSION=5 state hash, so a hash-visible supply gain must be
            // derivable from `played_cards` to stay replay-identical (see
            // `engine::work::b103_owner`). Mirror a played B103 the way a real
            // play leaves the seat, then register the rule the play dispatcher
            // registers.
            game.public.players[0].played_cards.push("B103".to_owned());
            register_played_card_special_ops(&mut game.public.players[0], "B103");
        }
        game
    }

    fn act(space: Space) -> Action {
        Action {
            space,
            detail: Detail::None,
        }
    }

    #[test]
    fn b103_declined_meeting_place_grants_one_food() {
        // Without the rule the card-enabled Meeting Place grants nothing, so
        // compare the owner's game against a game without the rule instead of
        // absolute values.
        let mut with_rule = b103_game(true);
        let mut without_rule = b103_game(false);
        let food_before = with_rule.public.players[0].supply.food;
        let base_before = without_rule.public.players[0].supply.food;
        let r1 = with_rule.execute_work(0, &act(Space::MeetingPlace));
        let r2 = without_rule.execute_work(0, &act(Space::MeetingPlace));
        let food_rule = with_rule.public.players[0].supply.food - food_before;
        let food_base = without_rule.public.players[0].supply.food - base_before;
        r1.unwrap();
        r2.unwrap();
        assert_eq!(food_base, 0);
        assert_eq!(food_rule, food_base + 1);
        assert_eq!(with_rule.public.players[0].supply.vegetable, 0);
    }

    #[test]
    fn b103_declined_major_improvement_grants_one_vegetable() {
        let mut game = b103_game(true);
        let veg_before = game.public.players[0].supply.vegetable;
        let food_before = game.public.players[0].supply.food;
        let r = game.execute_work(0, &act(Space::MajorImprovement));
        let veg_delta = game.public.players[0].supply.vegetable - veg_before;
        let food_delta = game.public.players[0].supply.food - food_before;
        r.unwrap();
        assert_eq!(veg_delta, 1);
        assert_eq!(food_delta, 0);
    }

    #[test]
    fn b103_decline_requires_the_played_card() {
        // Without a played B103 (no ownership, no registered rule) the
        // Major Improvement action still demands a real improvement and the
        // decline compensation never fires.
        let mut game = b103_game(false);
        let r = game.execute_work(0, &act(Space::MajorImprovement));
        assert!(r.is_err());
        assert_eq!(game.public.players[0].supply.vegetable, 0);
    }

    #[test]
    fn b103_decline_grant_is_derivable_from_played_cards_alone() {
        // Replay-safety regression (#2691/#2715 paired-eval draft replay): the
        // grant must fire from the hash-visible played-card fact even when the
        // registered rule was never seeded, because the engine re-derives the
        // registration at the decline site.
        let mut game = Game::with_cards(
            Config {
                seed: 7,
                additional_action_space_enabled: false,
                players: 2,
            },
            crate::cards::card_set_for_game(2, true),
        )
        .expect("card-enabled 2-player game");
        game.public.players[0].played_cards.push("B103".to_owned());
        let food_before = game.public.players[0].supply.food;
        game.execute_work(0, &act(Space::MeetingPlace)).unwrap();
        assert_eq!(game.public.players[0].supply.food, food_before + 1);
        assert_eq!(
            game.public.players[0]
                .special_ops
                .decline_improvement_grants,
            vec![DeclineImprovementGrantRule::field_merchant_b103()]
        );
    }
}

/// B092 靴下編み (Little Stick Knitter), Issue #2278: the registered
/// definition and the contract of the rule it carries. The round-4, spare-room
/// and full-house scenes follow the old PR #1147 test
/// `b092_little_stick_knitter_grants_family_growth_from_round_5_on_sheep_market`.
/// Live worker dispatch is split 2/2 of Issue #2197, so each scene uses the
/// Sheep Market through the engine and then resolves the definition's own rule
/// with `ActionTimingScenario`.
#[cfg(test)]
mod b092_little_stick_knitter_tests {
    use super::super::super::*;
    use crate::action_timing_ops::{
        ActionSpaceCondition, ActionTimingEffect, ActionTimingOutcome, ActionTimingPhase,
        ActionTimingRule, ActionTimingScenario, GrantedActionOutcome, GrantedTimingAction,
    };
    use crate::card_pool::Eligibility;
    use crate::engine::{Action, AnimalPlan, Detail};
    use crate::model::{Animal, Game, Player, Space};

    fn b092_set() -> CardSet {
        CardSet {
            definitions: verified_band_b_cards(),
        }
    }

    /// The rule carried by the definition: its only effect.
    fn b092_rule() -> ActionTimingRule {
        let set = b092_set();
        let card = set.definition("B092").expect("B092 is defined");
        let [CardEffect::Passive { rule }] = card.effects.as_slice() else {
            panic!("B092 has one passive effect, got {:?}", card.effects);
        };
        let PassiveRule::ActionTiming(rule) = rule else {
            panic!("B092 carries an action-timing rule, got {rule:?}");
        };
        rule.clone()
    }

    /// A valid two-player game at the start of `round`. Seat 0 moves first and
    /// holds the definition's rule; both seats have two people in three rooms.
    fn b092_scenario(round: u8) -> ActionTimingScenario {
        let mut scenario = ActionTimingScenario::new(2, 401)
            .with_extra_room(0, 1)
            .with_extra_room(1, 1)
            .with_timing_rule(0, b092_rule());
        let game = scenario.game_mut();
        game.public.start_player = 0;
        while game.public.round < round {
            game.start_round().expect("the next round opens");
        }
        scenario
    }

    /// The active player places a person on a space without further choices.
    fn place(game: &mut Game, space: Space) {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("the placement resolves");
    }

    /// The active player uses the Sheep Market and releases every sheep.
    fn use_sheep_market(game: &mut Game) {
        let sheep = game.public.animal_accumulations[&Space::SheepMarket];
        game.apply(Action {
            space: Space::SheepMarket,
            detail: Detail::Animals(AnimalPlan::discard_all(Animal::Sheep, sheep)),
        })
        .expect("the Sheep Market resolves");
    }

    /// Resolve what `player`'s own rules grant for that player's Sheep Market
    /// use, declining anything optional. Empty when no rule triggers.
    fn resolve_rules(
        scenario: &mut ActionTimingScenario,
        player: usize,
    ) -> Vec<Result<GrantedActionOutcome, String>> {
        let triggered = scenario
            .trigger_space_timing(
                player,
                ActionTimingPhase::OnActionSpaceUse,
                Space::SheepMarket,
                false,
                None,
            )
            .expect("matching a rule cannot fail");
        triggered
            .into_iter()
            .map(|(card_id, outcome)| {
                assert_eq!(card_id, "B092");
                let ActionTimingOutcome::PendingGrantedAction(action) = outcome else {
                    panic!("B092 grants an action, got {outcome:?}");
                };
                scenario.run_granted_action(player, action, None)
            })
            .collect()
    }

    #[test]
    fn b092_definition_carries_the_little_stick_knitter_rule() {
        let set = b092_set();
        let card = set.definition("B092").expect("B092 is defined");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.use_limit, None);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);

        let expected = ActionTimingRule {
            card_id: "B092".to_owned(),
            phase: ActionTimingPhase::OnActionSpaceUse,
            condition: ActionSpaceCondition::SheepMarketFromRound(5),
            effect: ActionTimingEffect::GrantAction(GrantedTimingAction::FamilyGrowthIfRoom),
            optional: false,
        };
        assert_eq!(b092_rule(), expected);
    }

    #[test]
    fn b092_is_registered_but_not_dealt_until_its_rule_is_wired() {
        let registry = crate::registry::build_default_registry().expect("default registry builds");
        let card = registry
            .get_by_external("B092")
            .expect("B092 is in the default registry");
        for players in 2..=4 {
            let eligible = card.review.eligibility_at(players);
            assert_eq!(eligible, Some(Eligibility::Yes));
            let dealt = card_set_for_game(players, true);
            assert!(
                dealt.definition("B092").is_none(),
                "B092 would do nothing in a real {players}-player game yet"
            );
        }
    }

    #[test]
    fn b092_play_changes_neither_family_nor_supply() {
        let set = b092_set();
        let mut player = Player::new(0, 2);
        let supply = player.supply.clone();
        let mut hand = vec!["B092".to_owned()];
        play(
            &set,
            &mut hand,
            &mut player,
            "B092",
            CardKind::Occupation,
            5,
            0,
        )
        .expect("B092 has no cost and no prerequisite");
        assert!(hand.is_empty());
        assert_eq!(player.played_cards, vec!["B092"]);
        assert_eq!(player.supply, supply);
        assert_eq!((player.family, player.newborns), (2, 0));
    }

    #[test]
    fn b092_sheep_market_grows_the_family_from_round_5() {
        for round in [5, 14] {
            let mut scenario = b092_scenario(round);
            use_sheep_market(scenario.game_mut());
            assert_eq!(
                resolve_rules(&mut scenario, 0),
                vec![Ok(GrantedActionOutcome::FamilyGrown { new_family: 3 })],
                "round {round}"
            );
            let owner = scenario.player(0);
            assert_eq!((owner.family, owner.newborns), (3, 1), "round {round}");
        }
    }

    #[test]
    fn b092_round_4_sheep_market_does_not_grow_the_family() {
        let mut scenario = b092_scenario(4);
        use_sheep_market(scenario.game_mut());
        assert!(resolve_rules(&mut scenario, 0).is_empty());
        let owner = scenario.player(0);
        assert_eq!((owner.family, owner.newborns), (2, 0));
    }

    #[test]
    fn b092_full_house_does_not_grow_and_play_goes_on() {
        // Three people already fill the three rooms.
        let mut scenario = b092_scenario(5).with_family(0, 3);
        use_sheep_market(scenario.game_mut());
        let before = scenario.game().state_hash();
        assert_eq!(
            resolve_rules(&mut scenario, 0),
            vec![Err("no room available for family growth".to_owned())]
        );
        assert_eq!(scenario.game().state_hash(), before);
        let owner = scenario.player(0);
        assert_eq!((owner.family, owner.newborns), (3, 0));

        // The refused growth leaves nothing to resolve: both seats still act.
        place(scenario.game_mut(), Space::DayLaborer);
        place(scenario.game_mut(), Space::Fishing);
    }

    #[test]
    fn b092_other_players_sheep_market_use_does_not_trigger() {
        let mut scenario = b092_scenario(5);
        place(scenario.game_mut(), Space::DayLaborer);
        assert_eq!(scenario.game().public.active_player, 1);
        use_sheep_market(scenario.game_mut());
        assert!(resolve_rules(&mut scenario, 1).is_empty());
        for seat in 0..2 {
            let player = scenario.player(seat);
            assert_eq!((player.family, player.newborns), (2, 0), "seat {seat}");
        }
    }

    #[test]
    fn b092_newborn_is_not_placed_before_the_next_round() {
        let mut scenario = b092_scenario(5);
        use_sheep_market(scenario.game_mut());
        assert_eq!(resolve_rules(&mut scenario, 0).len(), 1);
        assert_eq!(scenario.player(0).newborns, 1);

        // The other three adult placements close round 5: seats 1, 0 and 1.
        for space in [Space::DayLaborer, Space::Fishing, Space::GrainSeeds] {
            assert_eq!(scenario.game().public.round, 5);
            place(scenario.game_mut(), space);
        }
        let public = &scenario.game().public;
        assert_eq!(public.round, 6, "the newborn adds no round-5 placement");
        assert_eq!(public.work_quota, vec![3, 2]);
    }
}

/// Tests for B024 投げ縄 (Lasso) (Issue #2678): the owner may place a second
/// family member in the same work phase when at least one of the consecutive
/// placements is the livestock market. The grant rides the engine-side
/// consecutive-placement vocabulary (`consecutive_bonus_remaining`) instead of
/// a card effect.
#[cfg(test)]
mod b024_lasso_tests {
    use super::super::super::*;
    use crate::model::{Config, Game};

    #[test]
    fn b024_definition_matches_spec() {
        let cards = verified_band_b_cards();
        let card = cards
            .iter()
            .find(|c| c.id == "B024")
            .expect("B024 in band B");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Reed, 1)]);
        assert_eq!(card.points, 0);
        assert!(
            card.effects.is_empty(),
            "B024's grant is wired in the engine"
        );
        assert_eq!(
            card.post_play,
            PostPlayDestination::PlayedArea,
            "not a traveling card"
        );
    }

    #[test]
    fn b024_grants_consecutive_bonus_when_conditions_met() {
        let mut game = Game::with_cards(
            Config::default(),
            verified_basic_card_set(2).expect("two-player base set"),
        )
        .unwrap();
        game.public.players[0].played_cards.push("B024".to_string());
        use crate::model::RoundCard;
        if !game.public.revealed.contains(&RoundCard::SheepMarket) {
            game.public.revealed.push(RoundCard::SheepMarket);
        }
        game.grant_b024_consecutive_bonus(0);
        assert_eq!(
            game.public.consecutive_bonus_remaining[0], 1,
            "2 workers + market available -> bonus granted"
        );
    }

    #[test]
    fn b024_no_bonus_with_only_one_worker_left() {
        let mut game = Game::with_cards(
            Config::default(),
            verified_basic_card_set(2).expect("two-player base set"),
        )
        .unwrap();
        game.public.players[0].played_cards.push("B024".to_string());
        game.public.workers_placed[0] = 1; // only 1 of 2 workers remains
        game.grant_b024_consecutive_bonus(0);
        assert!(
            game.public.consecutive_bonus_remaining.is_empty(),
            "need 2 remaining workers for the ability"
        );
    }

    #[test]
    fn b024_no_bonus_without_livestock_market() {
        let mut game = Game::with_cards(
            Config::default(),
            verified_basic_card_set(2).expect("two-player base set"),
        )
        .unwrap();
        game.public.players[0].played_cards.push("B024".to_string());
        // Occupy every livestock market.
        for s in [Space::SheepMarket, Space::PigMarket, Space::CattleMarket] {
            game.public.used.insert(s);
        }
        game.grant_b024_consecutive_bonus(0);
        assert!(
            game.public.consecutive_bonus_remaining.is_empty(),
            "need an available livestock market"
        );
    }

    #[test]
    fn b024_no_bonus_without_the_card() {
        let mut game = Game::with_cards(
            Config::default(),
            verified_basic_card_set(2).expect("two-player base set"),
        )
        .unwrap();
        // No B024 in played_cards.
        game.grant_b024_consecutive_bonus(0);
        assert!(
            game.public.consecutive_bonus_remaining.is_empty(),
            "no card, no bonus"
        );
    }

    #[test]
    fn b024_consecutive_bonus_offer_can_be_declined() {
        let mut game = Game::with_cards(
            Config::default(),
            verified_basic_card_set(2).expect("two-player base set"),
        )
        .unwrap();
        game.public.players[0].played_cards.push("B024".to_string());
        game.public.workers_placed[0] = 1; // first of the pair already placed
        game.public.consecutive_bonus_remaining.resize(1, 0);
        game.public.consecutive_bonus_remaining[0] = 1; // offer only
        game.public.active_player = 0;

        game.next_worker_or_round(None, None)
            .expect("consecutive turn advances");
        assert_eq!(game.public.active_player, 1, "ordinary rotation");
        assert_eq!(
            game.public.consecutive_bonus_remaining[0], 0,
            "unused offer expires"
        );
    }

    #[test]
    fn b024_consecutive_bonus_consumed_passes_turn() {
        let mut game = Game::with_cards(
            Config::default(),
            verified_basic_card_set(2).expect("two-player base set"),
        )
        .unwrap();
        game.public.players[0].played_cards.push("B024".to_string());
        game.public.workers_placed = vec![2, 0]; // player 0 done, player 1 pending
        game.public.work_quota = vec![2, 2];
        // no bonus active: an empty ledger reads as 0 for every seat
        game.public.active_player = 0;

        game.next_worker_or_round(None, None)
            .expect("turn advances");
        assert_eq!(game.public.active_player, 1, "turn passes to next player");
    }
}

/// Tests for B136 執事 (House Steward) (Issue #2367): the on-play
/// remaining-rounds wood table (1/3/6/9 rounds -> 1/2/3/4 wood) and the
/// all-player end-scoring most-rooms 3-point bonus. The immediate-gain cases
/// ride the production play dispatcher, which owns the remaining-rounds
/// determination (`15 - current_round`, counting the play round — the merged
/// A135 convention); the scoring cases ride the shared
/// `all_player_end_game_bonuses` / `standings_with_cards` integration.
#[cfg(test)]
mod b136_house_steward_tests {
    use super::super::super::*;
    use crate::cards::CardState;
    use std::collections::BTreeMap;

    fn b136_set() -> CardSet {
        CardSet {
            definitions: verified_band_b_cards(),
        }
    }

    /// Dispatches the B136 play at `round` (1..=14) through the production
    /// play dispatcher (`card_events::dispatch_play`).
    fn dispatch_b136_play(set: &CardSet, player: &mut Player, round: u8) {
        let mut cards = CardState {
            hands: vec![vec!["B136".to_owned()], vec![]],
            ..Default::default()
        };
        let mut players = vec![player.clone(), Player::new(1, 0)];
        // dispatch_play runs after the card enters the played area.
        players[0].played_cards.push("B136".to_owned());
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut budget = 64u32;
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut pending = None;
        crate::card_events::dispatch_play(
            set,
            0,
            "B136",
            0,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            round,
            &std::collections::BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            true,
        )
        .expect("dispatch_play B136");
        assert!(pending.is_none(), "B136 must not create a pending decision");
        *player = players[0].clone();
    }

    #[test]
    fn b136_definition_matches_printed_table_and_most_rooms_bonus() {
        let set = b136_set();
        let card = set.definition("B136").expect("B136 is defined");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        // 3+ players only (ledger eligible_2 = no; same guard as A135 家畜官).
        assert!(matches!(
            card.effects.first(),
            Some(CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3)
            })
        ));
        // Printed table rows, in print order.
        let rows: Vec<(u8, Good, u32)> = card
            .effects
            .iter()
            .filter_map(|effect| match effect {
                CardEffect::OnPlayGainIfRemainingRounds {
                    remaining_rounds,
                    good,
                    amount,
                } => Some((*remaining_rounds, *good, *amount)),
                _ => None,
            })
            .collect();
        assert_eq!(
            rows,
            vec![
                (1, Good::Wood, 1),
                (3, Good::Wood, 2),
                (6, Good::Wood, 3),
                (9, Good::Wood, 4),
            ]
        );
        // End scoring: all players tied for the most rooms get 3 points.
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::AllPlayerEndGameBonus {
                rule: AllPlayerScoreBonusRule::MostRooms(3)
            }
        )));
    }

    /// Printed table: 1/3/6/9 not-yet-started rounds -> 1/2/3/4 wood,
    /// granted immediately on play (remaining rounds = 15 - current round,
    /// the merged A135 convention: round 6/9/12/14 -> 9/6/3/1 remaining).
    #[test]
    fn b136_remaining_rounds_table_gains_wood_immediately() {
        let set = b136_set();
        for (round, expected_wood) in [(6u8, 4u32), (9, 3), (12, 2), (14, 1)] {
            let mut player = Player::new(0, 0);
            dispatch_b136_play(&set, &mut player, round);
            assert_eq!(player.supply.wood, expected_wood, "round {round}");
            for good in [
                Good::Clay,
                Good::Reed,
                Good::Stone,
                Good::Food,
                Good::Grain,
                Good::Vegetable,
            ] {
                assert_eq!(player.supply.get(good), 0, "round {round} good {good:?}");
            }
        }
    }

    /// Remaining-round counts outside the printed table grant nothing.
    #[test]
    fn b136_non_table_remaining_rounds_gain_nothing() {
        let set = b136_set();
        // Round 1 -> 14 remaining; round 10 -> 5 remaining. Neither is a row.
        for round in [1u8, 10u8] {
            let mut player = Player::new(0, 0);
            dispatch_b136_play(&set, &mut player, round);
            for good in [
                Good::Wood,
                Good::Clay,
                Good::Reed,
                Good::Stone,
                Good::Food,
                Good::Grain,
                Good::Vegetable,
            ] {
                assert_eq!(player.supply.get(good), 0, "round {round} good {good:?}");
            }
        }
    }

    /// At end scoring every player tied for the most rooms scores the 3-point
    /// bonus — holder or not — through the shared standings integration.
    #[test]
    fn b136_most_rooms_tie_scores_every_leader_in_standings() {
        let set = b136_set();
        let mut owner = Player::new(0, 0); // 2 rooms (starting hut)
        owner.played_cards.push("B136".to_owned());
        owner.farm[2].tile = Tile::Room; // 3 rooms
        let tied_non_owner = {
            let mut p = Player::new(1, 0);
            p.farm[2].tile = Tile::Room; // 3 rooms
            p
        };
        let lower = Player::new(2, 0); // 2 rooms
        let players = vec![owner, tied_non_owner, lower];
        assert_eq!(
            all_player_end_game_bonuses(&set, &players),
            vec![3, 3, 0],
            "both most-rooms leaders score even when only one owns B136"
        );
        let standings = crate::score::standings_with_cards(
            &crate::score::ScoringInput::with_uniform_hand_len(&players, 0),
            &set,
        )
        .unwrap();
        for score in &standings.scores[..2] {
            assert_eq!(score.categories.get("card_bonus"), Some(&3));
        }
        assert_eq!(standings.scores[2].categories.get("card_bonus"), Some(&0));
    }

    /// A sole most-rooms leader scores alone. Every player always keeps the
    /// 2-room starting hut, so the family all-zero policy cannot trigger for
    /// rooms in a real game.
    #[test]
    fn b136_most_rooms_sole_non_owner_leader_scores() {
        let set = b136_set();
        let mut owner = Player::new(0, 0);
        owner.played_cards.push("B136".to_owned());
        let mut leader = Player::new(1, 0);
        leader.farm[2].tile = Tile::Room;
        assert_eq!(
            all_player_end_game_bonuses(&set, &[owner, leader]),
            vec![0, 3]
        );
    }

    /// The card joins the deal pools at 3/4 players (ledger eligibility) and
    /// stays out of the two-player pool.
    #[test]
    fn b136_pools_at_three_plus_players_only() {
        assert!(
            crate::cards::card_set_for_game(2, true)
                .definition("B136")
                .is_none(),
            "B136 must stay out of the two-player pool"
        );
        for seats in [3usize, 4] {
            assert!(
                crate::cards::card_set_for_game(seats, true)
                    .definition("B136")
                    .is_some(),
                "B136 must be dealable at {seats} players"
            );
        }
    }

    #[test]
    fn b136_reachable_via_default_registry() {
        let registry = crate::registry::build_default_registry().expect("default registry builds");
        let card_id = registry.card_id("B136").expect("B136 has a CardId");
        let card = registry.get(card_id).expect("B136 is retrievable");
        assert_eq!(card.external_id, "B136");
        assert!(card
            .effects
            .iter()
            .any(|effect| matches!(effect, CardEffect::OnPlayGainIfRemainingRounds { .. })));
        assert!(card
            .effects
            .iter()
            .any(|effect| matches!(effect, CardEffect::AllPlayerEndGameBonus { .. })));
    }

    /// Engine-level scenario: playing B136 at 3 players in round 6 (9 rounds
    /// not yet started) grants 4 wood through the real Lessons play path.
    #[test]
    fn b136_game_play_at_round_6_grants_4_wood() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        let set = crate::cards::card_set_for_game(3, true);
        let mut hands = vec![vec!["B136".to_owned()], vec![], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut available = set
                .definitions
                .iter()
                .filter(|c| c.id != "B136" && c.kind == kind);
            for (seat, hand) in hands.iter_mut().enumerate() {
                let occupied = usize::from(seat == 0 && kind == CardKind::Occupation);
                hand.extend(available.by_ref().take(7 - occupied).map(|c| c.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 3,
                seed: 0,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("B136 test game");
        // Round 6 leaves 15 - 6 = 9 rounds not yet started.
        game.public.round = 6;
        let wood_before = game.public.players[0].supply.wood;
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B136".into(),
            },
        })
        .expect("playing B136 at round 6 succeeds");
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "B136"));
        assert_eq!(game.public.players[0].supply.wood, wood_before + 4);
    }
}

/// B043 料理店 (Chophouse) pays its printed 「2 木/2 レンガ」 branch from the
/// supply the payment actually sees: mandatory pre-cost income (B075
/// 木工作業場 credits 1 wood before improvement costs) is credited and the
/// empty base cost paid before `apply_minor_choice` charges the branch. The
/// engine's pre-payment choice validation must judge the chosen option
/// against that same supply — validating against the raw stock rejected a
/// legal play with `cannot pay chosen alternative cost` (the m7 seeded
/// benchmark failure this PR's deal-pool change exposed).
#[cfg(test)]
mod b043_chophouse_payment_tests {
    use super::super::super::*;
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game};

    /// Two-player game with B043 in seat 0's minor-improvement hand, mirroring
    /// the A004 scenario harness (fixed 7 minors + 7 occupations per seat).
    fn b043_game() -> Game {
        let mut set = verified_basic_card_set(2).expect("verified 2-player set");
        for id in ["B043", "B075"] {
            if set.definition(id).is_none() {
                // B043 moved to src/cards/per_card/B043.rs (Issue #3109), so
                // the per-card collector is searched as well; B075 still comes
                // from the band B pool.
                let card = verified_band_b_cards()
                    .into_iter()
                    .chain(crate::cards::all_per_card_definitions())
                    .find(|card| card.id == id)
                    .unwrap_or_else(|| panic!("{id} must be in the band B or per-card pool"));
                set.definitions.push(card);
            }
        }
        let mut hand0: Vec<String> = vec!["B043".to_owned()];
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement && hand0.len() < 7 && card.id != "B043" {
                hand0.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand0.len() < 14 {
                hand0.push(card.id.clone());
            }
        }
        let mut hand1: Vec<String> = Vec::new();
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand1.len() < 7 && !hand0.contains(&card.id) {
                hand1.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement
                && hand1.len() < 14
                && !hand0.contains(&card.id)
            {
                hand1.push(card.id.clone());
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            set,
            vec![hand0, hand1],
            0,
        )
        .expect("B043 scenario game setup")
    }

    fn play_b043_wood_branch(game: &mut Game) -> Result<(), String> {
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinorChoice {
                card_id: "B043".into(),
                option: 0,
            },
        })
    }

    /// 1 raw wood + B075's 1 credited wood pays the 2-wood branch.
    #[test]
    fn b043_two_wood_branch_pays_from_b075_pre_cost_income() {
        let mut game = b043_game();
        game.public.players[0].played_cards.push("B075".to_owned());
        game.public.players[0].supply.wood = 1;

        play_b043_wood_branch(&mut game)
            .expect("B075's credited wood must fund B043's 2-wood branch");

        let p0 = &game.public.players[0];
        assert_eq!(
            p0.supply.wood, 0,
            "1 raw + 1 credited wood pays exactly the 2-wood branch"
        );
        assert!(p0.played_cards.iter().any(|id| id == "B043"));
    }

    /// Without B075 the same action data still fails closed on the raw stock:
    /// 1 wood cannot pay the 2-wood branch, and nothing is charged.
    #[test]
    fn b043_two_wood_branch_without_income_still_fails_closed() {
        let mut game = b043_game();
        game.public.players[0].supply.wood = 1;

        let err =
            play_b043_wood_branch(&mut game).expect_err("1 raw wood cannot pay the 2-wood branch");
        assert!(
            err.contains("cannot pay chosen alternative cost"),
            "unexpected error: {err}"
        );
        assert!(
            !game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "B043"),
            "a rejected play must not move B043 to the played area"
        );
        assert_eq!(game.public.players[0].supply.wood, 1);
    }
}
