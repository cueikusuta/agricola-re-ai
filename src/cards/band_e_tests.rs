//! Unit tests extracted from `src/cards/band_e.rs`.

#[cfg(test)]
mod verified_band_e_tests {
    use super::super::super::*;
    use crate::model::{Config, Game};

    /// A card set carrying E037's real definition and nothing else that scores,
    /// so `end_game_bonus` reflects only E037.
    fn e037_set() -> CardSet {
        CardSet {
            definitions: verified_band_e_cards()
                .into_iter()
                .filter(|card| card.id == "E037")
                .collect(),
        }
    }

    fn e037_player_with_cattle(cattle: u32) -> Player {
        let mut player = Player::new(0, 0);
        if cattle > 0 {
            player.pastures.push(crate::model::Pasture {
                id: 0,
                cells: vec![0, 1],
                animal: Some(crate::model::Animal::Cattle),
                quantity: cattle,
            });
        }
        player
    }

    #[test]
    fn e037_definition_is_registered_in_default_card_sets() {
        for players in [2usize, 3, 4] {
            let set = crate::cards::card_set_for_game(players, true);
            let card = set.definition("E037").expect("E037 must be in the pool");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![]);
            assert_eq!(card.points, 0);
        }
    }

    #[test]
    fn e037_on_play_food_spec_case() {
        // Spec case E037-on-play-food: with 1 cattle, playing the card gains 1 food.
        let set = e037_set();
        let mut player = e037_player_with_cattle(1);
        let mut hand = vec!["E037".to_owned()];
        let food_before = player.supply.get(Good::Food);
        crate::cards::play(
            &set,
            &mut hand,
            &mut player,
            "E037",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .expect("E037 must be playable with 1 cattle");
        assert_eq!(player.supply.get(Good::Food), food_before + 1);
        assert_eq!(hand, Vec::<String>::new(), "card moved to played");
        assert_eq!(player.played_cards, vec!["E037".to_owned()]);
        assert_eq!(player.card_points, 0, "printed points stay 0");
    }

    #[test]
    fn e037_requires_one_cattle_to_play() {
        let set = e037_set();
        let card = set.definition("E037").expect("E037 definition").clone();
        let without = e037_player_with_cattle(0);
        let with = e037_player_with_cattle(1);
        assert!(!crate::cards::can_play(&set, &card, &without, 1, 0));
        assert!(crate::cards::can_play(&set, &card, &with, 1, 0));

        let mut player = e037_player_with_cattle(0);
        let mut hand = vec!["E037".to_owned()];
        assert!(crate::cards::play(
            &set,
            &mut hand,
            &mut player,
            "E037",
            CardKind::MinorImprovement,
            1,
            0
        )
        .is_err());
    }

    #[test]
    fn e037_end_game_bonus_spec_cases() {
        let set = e037_set();
        // Spec cases E037-normal and E037-not-triggered use the live final
        // cattle count, including after the prerequisite was once satisfied.
        for (cattle, expected) in [(0, 3), (1, 0), (4, 0)] {
            let mut player = e037_player_with_cattle(cattle);
            player.played_cards.push("E037".to_owned());
            assert_eq!(
                crate::cards::end_game_bonus(&set, crate::score::ScoringInput::new(&player, 0)),
                expected,
                "cattle = {cattle}"
            );
        }
    }

    #[test]
    fn e124_on_play_gains_two_wood_and_two_stone() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut player = Player::new(0, 0);
        player.supply.wood = 0;
        player.supply.stone = 0;

        apply_on_play_effects(&set, &mut player, "E124").expect("E124 on-play effects resolve");

        assert_eq!(player.supply.wood, 2);
        assert_eq!(player.supply.stone, 2);

        // The penalty includes the goods granted by E124 itself if left
        // unspent: 2 wood + 2 stone in the stock score -4 (PR #754 regression).
        player.played_cards.push("E124".into());
        assert_eq!(
            end_game_bonus_for_definitions(
                &set.definitions,
                crate::score::ScoringInput::new(&player, 0)
            ),
            -4
        );
    }

    #[test]
    fn e124_scoring_penalizes_only_wood_and_stone_in_supply() {
        let definitions = verified_band_e_cards();
        let mut player = Player::new(0, 0);
        player.played_cards.push("E124".into());
        player.supply.wood = 3;
        player.supply.stone = 2;
        player.supply.reed = 4;
        player.supply.clay = 2;
        player.supply.food = 5;
        player.supply.grain = 6;
        player.supply.vegetable = 7;

        assert_eq!(
            end_game_bonus_for_definitions(
                &definitions,
                crate::score::ScoringInput::new(&player, 0)
            ),
            -5
        );

        player.supply.wood = 0;
        player.supply.stone = 0;
        assert_eq!(
            end_game_bonus_for_definitions(
                &definitions,
                crate::score::ScoringInput::new(&player, 0)
            ),
            0
        );
    }

    #[test]
    fn e124_definition_is_free_zero_point_occupation_in_experimental_pool() {
        let card = verified_band_e_cards()
            .into_iter()
            .find(|card| card.id == "E124")
            .expect("E124 is registered");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::EndGameBonus {
                rule: ScoreBonusRule::WoodStoneSupplyPenalty
            }
        )));

        let experimental = card_set_for_game(2, true);
        assert!(experimental.definition("E124").is_some());
        let official = card_set_for_game(2, false);
        assert!(official.definition("E124").is_none());
    }

    #[test]
    fn e132_veggie_lover_is_free_zero_point_occupation_with_feeding_and_scoring_effects() {
        let card = verified_band_e_cards()
            .into_iter()
            .find(|card| card.id == "E132")
            .expect("E132 is registered");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        // 収穫時: サプライの小麦1+野菜1を食料6へ（各収穫1回、任意）。
        assert!(card
            .effects
            .iter()
            .any(|effect| matches!(effect, CardEffect::HarvestFeedingOptionalExchange { .. })));
        // 得点計算時: ペア1/2/3組を2/4/6点へ（最終収穫後、上限3組）。
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::HarvestFinalBonusExchange {
                rule: crate::bonus_scoring_ops::HarvestBonusExchangeRule {
                    card_id,
                    phase: crate::bonus_scoring_ops::HarvestBonusPhase::AfterFinalHarvest,
                    cost_per_exchange,
                    points_per_exchange: 2,
                    cap: crate::bonus_scoring_ops::HarvestExchangeCap::Fixed(3),
                    ..
                },
            } if card_id == "E132"
                && cost_per_exchange.as_slice() == [(Good::Grain, 1), (Good::Vegetable, 1)]
        )));
    }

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
    fn e113_godmother_definition_matches_spec() {
        // E113 教母 (Godmother): occupation, no cost, 0 printed points, and
        // a single mandatory effect granting the owner 1 vegetable after
        // each of their own actual Family Growth actions
        // (data/bga-card-specs/E113.json, cases
        // E113-vegetable-on-family-growth / E113-multiple-family-growth /
        // E113-not-triggered-on-other-spaces). The reward observes the
        // family increase itself, so card-granted growth counts too.
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E113").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.use_limit, None);
        assert_eq!(
            card.effects,
            vec![CardEffect::AfterOwnFamilyGrowthGain {
                good: Good::Vegetable,
                amount: 1,
            }]
        );
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    }

    #[test]
    fn e136_cost_points_and_mechanism_integration() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E136").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        // On-play effect: highest unstarted-rounds tier (3/6/9) grants wood
        // 2/3/4 and one free fence build (non-cumulative).
        let effect = card
            .effects
            .iter()
            .find(|effect| matches!(effect, CardEffect::OnPlayUnstartedRoundsWoodAndFence { .. }))
            .expect("E136 carries the unstarted-rounds wood+fence effect");
        let CardEffect::OnPlayUnstartedRoundsWoodAndFence {
            good,
            thresholds,
            fence_spaces,
            build_fences_action,
        } = effect
        else {
            unreachable!("matched above");
        };
        assert_eq!(*good, Good::Wood);
        assert_eq!(*thresholds, vec![(3, 2), (6, 3), (9, 4)]);
        assert_eq!(*fence_spaces, 0);
        assert!(*build_fences_action, "E136 grants the normal-cost action");
        // End-game effect: all players tied for the most pastures get 2 points.
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::AllPlayerEndGameBonus {
                rule: AllPlayerScoreBonusRule::MostPastures(2)
            }
        )));
        // Absent from the two-player preset (E-deck cards beyond the base A/B pool).
        let preset = verified_basic_card_set(2).unwrap();
        assert!(preset.definition("E136").is_none());
    }

    fn dispatch_e136_play(set: &CardSet, player: &mut Player, round: u8) {
        let mut cards = CardState {
            hands: vec![vec!["E136".to_owned()], vec![]],
            ..Default::default()
        };
        let mut players = vec![player.clone(), Player::new(1, 0)];
        // dispatch_play runs after the card enters the played area.
        players[0].played_cards.push("E136".to_owned());
        let mut market = vec![];
        let mut well = std::collections::BTreeMap::new();
        let mut budget = 64u32;
        let mut uses = std::collections::BTreeMap::new();
        let limits = std::collections::BTreeMap::new();
        let mut pending = None;
        crate::card_events::dispatch_play(
            set,
            0,
            "E136",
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
        .expect("dispatch_play E136");
        assert!(pending.is_none(), "E136 must not create a pending decision");
        *player = players[0].clone();
    }

    #[test]
    fn e136_unstarted_rounds_grant_highest_tier_then_build_at_normal_cost() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        // Round 1 proves both the non-cumulative tier and the normal fence
        // cost: the 9+ tier grants 4 wood, then one legal single-cell pasture
        // consumes those 4 wood. The 6- and 3-round tiers cannot pay that cost.
        for (round, expected_wood, expected_pastures) in [
            (1, 0, 1),
            (5, 0, 1),
            (8, 3, 0),
            (11, 2, 0),
            (12, 0, 0),
            (14, 0, 0),
        ] {
            let mut player = Player::new(0, 0);
            dispatch_e136_play(&set, &mut player, round);
            assert_eq!(player.supply.wood, expected_wood, "round {round}");
            assert_eq!(
                player.pastures.len(),
                expected_pastures,
                "round {round} pasture count"
            );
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

    fn e136_player_with_pastures(id: usize, count: usize) -> Player {
        let mut player = Player::new(id, 0);
        for pasture_id in 0..count {
            let cells = vec![2 * pasture_id, 2 * pasture_id + 1];
            for &cell in &cells {
                player.farm[cell].tile = Tile::Pasture {
                    id: pasture_id as u8,
                };
            }
            player.pastures.push(crate::model::Pasture {
                id: pasture_id as u8,
                cells,
                animal: None,
                quantity: 0,
            });
        }
        player
    }

    #[test]
    fn e136_most_pastures_tie_scores_every_leader_in_standings() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut owner = e136_player_with_pastures(0, 2);
        owner.played_cards.push("E136".to_owned());
        let tied_non_owner = e136_player_with_pastures(1, 2);
        let lower = e136_player_with_pastures(2, 1);
        let players = vec![owner, tied_non_owner, lower];

        assert_eq!(
            all_player_end_game_bonuses(&set, &players),
            vec![2, 2, 0],
            "both leaders score even when one does not own E136"
        );
        let standings = crate::score::standings_with_cards(
            &crate::score::ScoringInput::with_uniform_hand_len(&players, 0),
            &set,
        )
        .unwrap();
        for score in &standings.scores[..2] {
            assert_eq!(score.categories.get("card_bonus"), Some(&2));
        }
        assert_eq!(standings.scores[2].categories.get("card_bonus"), Some(&0));
    }

    #[test]
    fn e136_most_pastures_single_non_owner_leader_and_all_zero_tie() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut owner = e136_player_with_pastures(0, 1);
        owner.played_cards.push("E136".to_owned());
        let leader = e136_player_with_pastures(1, 3);
        assert_eq!(
            all_player_end_game_bonuses(&set, &[owner, leader]),
            vec![0, 2]
        );

        let mut owner = Player::new(0, 0);
        owner.played_cards.push("E136".to_owned());
        let other = Player::new(1, 0);
        assert_eq!(
            all_player_end_game_bonuses(&set, &[owner, other]),
            vec![2, 2],
            "the shared zero policy allows an all-zero tie"
        );
    }

    #[test]
    fn e136_reachable_via_default_registry() {
        let registry = crate::registry::build_default_registry().expect("default registry builds");
        let card_id = registry.card_id("E136").expect("E136 has a CardId");
        let card = registry.get(card_id).expect("E136 is retrievable");
        assert_eq!(card.external_id, "E136");
        assert!(card
            .effects
            .iter()
            .any(|effect| matches!(effect, CardEffect::OnPlayUnstartedRoundsWoodAndFence { .. })));
        assert!(card
            .effects
            .iter()
            .any(|effect| matches!(effect, CardEffect::AllPlayerEndGameBonus { .. })));
    }

    #[test]
    fn e061_requires_two_grain_fields_and_is_absent_from_two_player_preset() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E061").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Clay, 2), (Good::Stone, 2)]);
        assert_eq!(card.points, 1);
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::HarvestStartGain {
                good: Good::Food,
                amount: 4
            }
        )));
        let mut p = Player::new(0, 0);
        p.supply.clay = 2;
        p.supply.stone = 2;
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p.farm[3].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        assert!(!can_play(&set, card, &p, 1, 0));
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        assert!(can_play(&set, card, &p, 1, 0));
        // 石を置かれた空き畑も栽培中とみなされ、2 畑の要件を満たす
        p.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[2].field_stones = 1;
        assert!(can_play(&set, card, &p, 1, 0));
        let preset = verified_basic_card_set(2).unwrap();
        assert!(
            preset.definition("E061").is_none(),
            "E061 must stay out of the A/B two-player preset"
        );
    }

    #[test]
    fn e112_grain_thief_is_registered_occupation_no_cost() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E112").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert!(card.effects.is_empty());
        assert!(matches!(card.post_play, PostPlayDestination::PlayedArea));
    }

    #[test]
    fn e112_leave_crop_yields_without_removing_the_stack() {
        use crate::harvest::FeedingPlan;
        use crate::model::{Crop, Tile};

        let mut game = Game::new(Config::default());
        game.replace_card_set(CardSet::new(verified_band_e_cards()));
        game.public.round = 4;
        let field = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        let p = &mut game.public.players[0];
        p.farm[2].tile = field;
        p.farm[3].tile = field;
        let before = p.supply.grain;
        let mut plans = vec![FeedingPlan::default(); game.public.players.len()];
        plans[0].e112_leave_crop_fields = vec![2];
        assert!(game.harvest_fields_with_plan(&plans).is_err());
        game.public.players[0].played_cards.push("E112".into());
        plans[0].e112_leave_crop_fields.push(2);
        assert!(game.harvest_fields_with_plan(&plans).is_err());
        plans[0].e112_leave_crop_fields.pop();
        game.harvest_fields_with_plan(&plans).unwrap();
        let p = &game.public.players[0];
        assert_eq!(p.supply.grain, before + 2);
        assert_eq!(p.farm[2].tile, field);
        assert_ne!(p.farm[3].tile, field);
    }

    /// E112 replaces the retained field's harvest entirely: the field's grain
    /// token stays AND the 1 grain comes from the general supply, so nothing
    /// is harvested from that tile and D126 畑の耕作者 (Field Cultivator) —
    /// which takes its top stack good "each time the owner harvests from a
    /// field tile" — must not fire for the retained field. The non-retained
    /// grain field still harvests normally and takes exactly one stack good.
    #[test]
    fn e112_retained_field_does_not_trigger_d126_field_cultivator() {
        use crate::card_stack::{get_stack, CardStack, CardStackKey, CardStackToken};
        use crate::harvest::FeedingPlan;
        use crate::model::{Crop, Good, Tile};

        // Band E set plus D126 so the per-harvest field hook is armed.
        let mut definitions = verified_band_e_cards();
        definitions.extend(
            verified_band_d_cards()
                .into_iter()
                .filter(|card| card.id == "D126"),
        );
        let mut game = Game::new(Config::default());
        game.replace_card_set(CardSet::new(definitions));
        game.public.round = 4;
        let retained_field = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        let (before_grain, before_wood, before_clay) = {
            let p = &mut game.public.players[0];
            p.farm[2].tile = retained_field;
            p.farm[3].tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
            };
            p.played_cards.push("E112".into());
            p.played_cards.push("D126".into());
            // Seed D126's LIFO stack exactly as its on-play CardStackLoad
            // does. TWO tokens make the trigger site observable: taking once
            // (only the harvested field 3) leaves the bottom wood; taking
            // twice (the old buggy order popped at the retained field too)
            // would empty the stack.
            let _previous = game.public.card_stacks.insert(
                CardStackKey {
                    player: 0,
                    card_id: "D126".to_owned(),
                },
                CardStack::new_stack(vec![
                    CardStackToken::Good(Good::Wood),
                    CardStackToken::Good(Good::Clay),
                ]),
            );
            (p.supply.grain, p.supply.wood, p.supply.clay)
        };
        let mut plans = vec![FeedingPlan::default(); game.public.players.len()];
        plans[0].e112_leave_crop_fields = vec![2];
        game.harvest_fields_with_plan(&plans).unwrap();
        let p = &game.public.players[0];
        // Field 2 keeps its planted grain and yields its supply grain; field 3
        // harvests its own 1 grain.
        assert_eq!(p.farm[2].tile, retained_field);
        assert_eq!(p.supply.grain, before_grain + 2);
        // D126 took its top good exactly ONCE — for the harvested field 3
        // (clay), never for the E112-retained field 2, from which nothing
        // was harvested. The bottom wood stays on the card.
        assert_eq!(p.supply.clay, before_clay + 1);
        assert_eq!(p.supply.wood, before_wood);
        let stack = get_stack(&game.public.card_stacks, 0, "D126")
            .expect("one take must keep the stack registered");
        assert_eq!(stack.len(), 1);
        assert_eq!(stack.peek().unwrap(), &CardStackToken::Good(Good::Wood));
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
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            0
        );
        // Fill most cells but leave one Empty -> still 0 (boundary: 14 of 15).
        for cell in p.farm.iter_mut().take(14) {
            cell.tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
            };
        }
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            0
        );
        // All 15 cells used (two rooms + 13 fields) -> +2.
        p.farm[14].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            2
        );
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
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&q, 0)),
            2
        );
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
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            2
        );

        // Same layout without the stable -> not all used -> 0.
        let mut q = p.clone();
        q.farm[14].stable = false;
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&q, 0)),
            0
        );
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
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            5
        );
        // 3 family members -> +3.
        p.family = 3;
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            3
        );
        // 4 family members -> +2.
        p.family = 4;
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            2
        );
        // 5 family members -> 0 (printed card pays nothing at 5).
        p.family = 5;
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            0
        );
        // 1 family member is not a listed row -> 0.
        p.family = 1;
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            0
        );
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
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            3
        );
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
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            2
        );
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
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            1
        );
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
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            0
        );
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
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            5
        );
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
        assert!(matches!(
            card.effects[0],
            CardEffect::AfterSowGainPerDistinctCropIncludingGrants { amount: 1 }
        ));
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
                        extra: false,
                    },
                    crate::engine::Plant {
                        cell: 2,
                        crop: Crop::Vegetable,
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

    /// Run one resolved sow through the engine's after-sow dispatcher
    /// (`EventKind::AfterSow`) with the rich payload built from `plantings`
    /// against the player's current farm (pasture tiles / planted fields
    /// must already be set up, exactly as after `engine::sow`).
    fn dispatch_after_sow(
        set: &CardSet,
        p: &mut Player,
        space: Space,
        plantings: Vec<crate::engine::Plant>,
        is_unconditional: bool,
    ) {
        use crate::pending::PendingDecision;
        let payload = crate::sow_hooks::SowPayload::from_plantings(
            p,
            Some(space),
            is_unconditional,
            &plantings,
            &[],
        );
        let mut cards = crate::cards::CardState::default();
        let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
        players[0] = std::mem::replace(p, Player::new(0, 0));
        let mut card_accumulations = std::collections::BTreeMap::new();
        let mut improvement_market = vec![];
        let mut delayed_well = std::collections::BTreeMap::new();
        let mut event_budget = 64u32;
        let mut card_uses = std::collections::BTreeMap::new();
        let mut card_uses_game = std::collections::BTreeMap::new();
        let card_use_limits = std::collections::BTreeMap::new();
        let mut pending: Option<PendingDecision> = None;
        crate::card_events::dispatch_after_sow_with_payload(
            set,
            0,
            Some(&payload),
            &mut cards,
            &mut players,
            &mut card_accumulations,
            &mut improvement_market,
            &mut delayed_well,
            1,
            &std::collections::BTreeSet::new(),
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
        )
        .unwrap();
        assert!(pending.is_none(), "after-sow dispatch must not pause");
        *p = std::mem::replace(&mut players[0], Player::new(0, 0));
    }

    fn plant(cell: usize, crop: Crop) -> crate::engine::Plant {
        crate::engine::Plant {
            cell,
            crop,
            extra: false,
        }
    }

    fn field_tile(p: &mut Player, cell: usize, crop: Crop, remaining: u8) {
        p.farm[cell].tile = Tile::Field {
            crop: Some(crop),
            remaining,
        };
    }

    fn remaining_of(p: &Player, cell: usize) -> u8 {
        match p.farm[cell].tile {
            Tile::Field { remaining, .. } => remaining,
            tile => panic!("cell {cell} is not a field: {tile:?}"),
        }
    }

    /// E071 牛糞 (Cow Patty): definition pins cost/points/prerequisite.
    #[test]
    fn e071_definition_cost_points_and_cattle_prerequisite() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E071").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 1);
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumAnimals {
                    animal: Animal::Cattle,
                    number: 1,
                }
            }
        )));
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::AfterSowExtraCropOnPastureAdjacent { amount: 1 }
        )));
        let preset = verified_basic_card_set(2).unwrap();
        assert!(preset.definition("E071").is_none());
    }

    /// E071-adjacent: a pasture-adjacent sown grain field gains 1 extra
    /// grain token (3 -> 4) from the general supply, not the owner's stock.
    #[test]
    fn e071_adjacent_grain_field_gains_one_extra_crop() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E071".into());
        // Pasture at cell 2 (0,2); field at cell 1 (0,1) is orthogonally
        // adjacent, field at cell 14 (2,4) is not. Sow through the real
        // engine sow (pays 1 grain per field from supply, plants 3), then
        // run the after-sow dispatch exactly as the GrainUtilization /
        // Cultivation sites do.
        p.farm[2].tile = Tile::Pasture { id: 0 };
        p.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[14].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.supply.grain = 5;
        crate::engine::sow(&mut p, &[plant(1, Crop::Grain), plant(14, Crop::Grain)]).unwrap();
        assert_eq!(remaining_of(&p, 1), 3);
        dispatch_after_sow(
            &set,
            &mut p,
            Space::GrainUtilization,
            vec![plant(1, Crop::Grain), plant(14, Crop::Grain)],
            true,
        );
        assert_eq!(remaining_of(&p, 1), 4);
        assert_eq!(remaining_of(&p, 14), 3);
        assert_eq!(p.supply.grain, 3);
    }

    /// E071-adjacent (vegetable): the extra token matches the planted type.
    #[test]
    fn e071_adjacent_vegetable_field_gains_one_extra_crop() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E071".into());
        p.farm[2].tile = Tile::Pasture { id: 0 };
        field_tile(&mut p, 1, Crop::Vegetable, 2);
        dispatch_after_sow(
            &set,
            &mut p,
            Space::GrainUtilization,
            vec![plant(1, Crop::Vegetable)],
            true,
        );
        assert_eq!(remaining_of(&p, 1), 3);
    }

    /// E071-not-adjacent: with no pasture next to the sown field (and with
    /// only a diagonal pasture) nothing is placed.
    #[test]
    fn e071_not_adjacent_places_nothing() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E071".into());
        // Pasture at cell 7 (1,2) is diagonal to cell 1 (0,1) and to
        // cell 13 (2,3); neither sown field is orthogonally adjacent.
        p.farm[7].tile = Tile::Pasture { id: 0 };
        field_tile(&mut p, 1, Crop::Grain, 3);
        field_tile(&mut p, 13, Crop::Vegetable, 2);
        dispatch_after_sow(
            &set,
            &mut p,
            Space::GrainUtilization,
            vec![plant(1, Crop::Grain), plant(13, Crop::Vegetable)],
            true,
        );
        assert_eq!(remaining_of(&p, 1), 3);
        assert_eq!(remaining_of(&p, 13), 2);
    }

    /// E079 土起こしシャベル (Field Spade): definition pins cost/points.
    #[test]
    fn e079_definition_cost_and_points() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E079").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::AfterSowGainIfSownAtLeast {
                good: Good::Stone,
                amount: 1,
                min_fields: 1,
            }
        )));
        let preset = verified_basic_card_set(2).unwrap();
        assert!(preset.definition("E079").is_none());
    }

    /// E079-sow-at-least-one: sowing 1 or 2 fields grants exactly 1 stone
    /// per sow action (once per action, not per field).
    #[test]
    fn e079_grants_one_stone_once_per_sow_action() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E079".into());
        field_tile(&mut p, 1, Crop::Grain, 3);
        dispatch_after_sow(
            &set,
            &mut p,
            Space::GrainUtilization,
            vec![plant(1, Crop::Grain)],
            true,
        );
        assert_eq!(p.supply.stone, 1);
        field_tile(&mut p, 2, Crop::Grain, 3);
        field_tile(&mut p, 3, Crop::Vegetable, 2);
        dispatch_after_sow(
            &set,
            &mut p,
            Space::GrainUtilization,
            vec![plant(2, Crop::Grain), plant(3, Crop::Vegetable)],
            true,
        );
        assert_eq!(p.supply.stone, 2);
    }

    /// E079 fires on any sow (the printed trigger has no "unconditional"
    /// restriction), including a restricted sow payload.
    #[test]
    fn e079_fires_on_restricted_sow_payload() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E079".into());
        field_tile(&mut p, 1, Crop::Vegetable, 2);
        dispatch_after_sow(
            &set,
            &mut p,
            Space::GrainUtilization,
            vec![plant(1, Crop::Vegetable)],
            false,
        );
        assert_eq!(p.supply.stone, 1);
    }

    /// E079-no-sow: an empty planting list and non-sow worker actions
    /// never grant the stone.
    #[test]
    fn e079_no_sow_no_stone() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E079".into());
        dispatch_after_sow(&set, &mut p, Space::GrainUtilization, vec![], true);
        dispatch_sow_action(&set, &mut p, Space::GrainUtilization, None);
        dispatch_sow_action(&set, &mut p, Space::Forest, None);
        after_worker(&set, &mut p, Space::DayLaborer).unwrap();
        assert_eq!(p.supply.stone, 0);
    }

    // E135 ピクルス作り (Pickler) tests
    // Spec: E135-pre-rounds / E135-scoring

    /// Plays E135 through the real `dispatch_play` path at `round` and
    /// returns the owner afterwards. `dispatch_play` runs after the card has
    /// entered the played area, matching the production play path.
    fn dispatch_e135_play(set: &CardSet, player: &mut Player, round: u8) {
        let mut cards = CardState {
            discarded: Default::default(),
            hands: vec![vec!["E135".to_owned()], vec![]],
            ..Default::default()
        };
        let mut players = vec![player.clone(), Player::new(1, 0)];
        players[0].played_cards.push("E135".to_owned());
        let mut market = vec![];
        let mut well = std::collections::BTreeMap::new();
        let mut budget = 64u32;
        let mut uses = std::collections::BTreeMap::new();
        let limits = std::collections::BTreeMap::new();
        let mut pending = None;
        crate::card_events::dispatch_play(
            set,
            0,
            "E135",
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
        .expect("dispatch_play E135");
        assert!(pending.is_none(), "E135 must not create a pending decision");
        *player = players[0].clone();
    }

    #[test]
    fn e135_pre_rounds_wood_gain_by_round() {
        // Complete rounds remaining = 14 - round (the current round does not
        // count): R1..=R5 (9+) -> 4 wood, R6..=R8 (6..=8) -> 3 wood,
        // R9..=R11 (3..=5) -> 2 wood, R12..=R13 (1..=2) -> 1 wood,
        // R14 (0) -> 0 wood. Covers the spec rounds 1/5/8/11/13/14.
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let expected: [(u8, u32); 14] = [
            (1, 4),
            (2, 4),
            (3, 4),
            (4, 4),
            (5, 4),
            (6, 3),
            (7, 3),
            (8, 3),
            (9, 2),
            (10, 2),
            (11, 2),
            (12, 1),
            (13, 1),
            (14, 0),
        ];
        for (round, wood) in expected {
            let mut p = Player::new(0, 0);
            dispatch_e135_play(&set, &mut p, round);
            assert_eq!(p.supply.wood, wood, "round {round}");
            for good in [
                Good::Clay,
                Good::Reed,
                Good::Stone,
                Good::Food,
                Good::Grain,
                Good::Vegetable,
            ] {
                assert_eq!(p.supply.get(good), 0, "round {round} good {good:?}");
            }
        }
    }

    #[test]
    fn e135_scoring_single_winner_most_vegetables() {
        // Single player has most vegetables -> gets 3 points
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p1 = Player::new(0, 0);
        let mut p2 = Player::new(1, 0);
        p1.played_cards.push("E135".into());
        // p1: 3 vegetables on fields + 2 in supply = 5 total
        p1.farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p1.farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p1.farm[3].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p1.supply.vegetable = 2;
        // p2: 1 vegetable on field + 0 in supply = 1 total
        p2.farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };

        let standings = crate::score::standings_with_cards(
            &crate::score::ScoringInput::with_uniform_hand_len(&[p1, p2], 0),
            &set,
        )
        .unwrap();
        // p1 should have +3 cross_player_card_bonus
        assert_eq!(
            standings.scores[0]
                .categories
                .get("cross_player_card_bonus"),
            Some(&3)
        );
        assert_eq!(
            standings.scores[1]
                .categories
                .get("cross_player_card_bonus"),
            None
        );
    }

    #[test]
    fn e135_scoring_tie_includes_non_holder() {
        // Every player tied for the global maximum gets 3 points, even if only
        // one of the tied players has E135.
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p1 = Player::new(0, 0);
        let mut p2 = Player::new(1, 0);
        let mut p3 = Player::new(2, 0);
        p1.played_cards.push("E135".into());
        // p1: 4 vegetables total
        p1.farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p1.farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p1.supply.vegetable = 2;
        // p2: 4 vegetables total (tied, but no E135)
        p2.farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p2.farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p2.supply.vegetable = 2;
        // p3: 2 vegetables total
        p3.farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p3.supply.vegetable = 1;

        let standings = crate::score::standings_with_cards(
            &crate::score::ScoringInput::with_uniform_hand_len(&[p1, p2, p3], 0),
            &set,
        )
        .unwrap();
        // Both global leaders, including non-holder p2, score +3.
        assert_eq!(
            standings.scores[0]
                .categories
                .get("cross_player_card_bonus"),
            Some(&3)
        );
        assert_eq!(standings.scores[1].categories.get("card_bonus"), Some(&3));
        assert_eq!(
            standings.scores[2]
                .categories
                .get("cross_player_card_bonus"),
            None
        );
    }

    #[test]
    fn e135_scoring_all_zero_vegetables_includes_non_holders() {
        // All seats tie at 0, and all score even though only one holds E135.
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p1 = Player::new(0, 0);
        let p2 = Player::new(1, 0);
        let p3 = Player::new(2, 0);
        p1.played_cards.push("E135".into());

        let standings = crate::score::standings_with_cards(
            &crate::score::ScoringInput::with_uniform_hand_len(&[p1, p2, p3], 0),
            &set,
        )
        .unwrap();
        assert_eq!(
            standings.scores[0]
                .categories
                .get("cross_player_card_bonus"),
            Some(&3)
        );
        for score in standings.scores.iter().skip(1) {
            assert_eq!(score.categories.get("card_bonus"), Some(&3));
        }
    }

    #[test]
    fn e135_scoring_non_holder_with_most_vegetables_scores() {
        // The comparison and recipients include every seat, not only card holders.
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p1 = Player::new(0, 0);
        let mut p2 = Player::new(1, 0);
        let mut p3 = Player::new(2, 0);
        p1.played_cards.push("E135".into());
        // p1: 5 vegetables
        p1.farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p1.farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p1.farm[3].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p1.supply.vegetable = 2;
        // p2: 3 vegetables
        p2.farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p2.farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p2.supply.vegetable = 1;
        // p3: 10 vegetables, most, but no E135
        for cell in p3.farm.iter_mut().take(6).skip(1) {
            cell.tile = Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1,
            };
        }
        p3.supply.vegetable = 5;

        let standings = crate::score::standings_with_cards(
            &crate::score::ScoringInput::with_uniform_hand_len(&[p1, p2, p3], 0),
            &set,
        )
        .unwrap();
        assert_eq!(
            standings.scores[0]
                .categories
                .get("cross_player_card_bonus"),
            None
        );
        assert_eq!(
            standings.scores[1]
                .categories
                .get("cross_player_card_bonus"),
            None
        );
        assert_eq!(standings.scores[2].categories.get("card_bonus"), Some(&3));
    }

    #[test]
    fn e135_scoring_counts_supply_vegetables_once() {
        // total_crop includes supply; it must not be added a second time when
        // comparing the global maximum.
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p1 = Player::new(0, 0);
        let mut p2 = Player::new(1, 0);
        p1.played_cards.push("E135".into());
        p1.supply.vegetable = 4;
        for cell in p2.farm.iter_mut().take(7).skip(1) {
            cell.tile = Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1,
            };
        }

        let standings = crate::score::standings_with_cards(
            &crate::score::ScoringInput::with_uniform_hand_len(&[p1, p2], 0),
            &set,
        )
        .unwrap();
        assert_eq!(
            standings.scores[0]
                .categories
                .get("cross_player_card_bonus"),
            None
        );
        assert_eq!(standings.scores[1].categories.get("card_bonus"), Some(&3));
    }

    #[test]
    fn e135_scoring_requires_card_in_play() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p1 = Player::new(0, 0);
        let mut p2 = Player::new(1, 0);
        for cell in p1.farm.iter_mut().take(5).skip(1) {
            cell.tile = Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1,
            };
        }
        p2.farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };

        let standings = crate::score::standings_with_cards(
            &crate::score::ScoringInput::with_uniform_hand_len(&[p1, p2], 0),
            &set,
        )
        .unwrap();
        for score in standings.scores {
            assert_eq!(score.categories.get("cross_player_card_bonus"), None);
        }
    }

    #[test]
    fn e135_card_definition() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E135").unwrap();
        assert_eq!(card.id, "E135");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        // 13 exact remaining-rounds (incl. current round) wood rows expand
        // the printed complete-rounds tiers 1+/3+/6+/9+ -> 1/2/3/4 wood:
        // incl. 2-3 -> 1, 4-6 -> 2, 7-9 -> 3, 10-14 -> 4.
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
                (2, Good::Wood, 1),
                (3, Good::Wood, 1),
                (4, Good::Wood, 2),
                (5, Good::Wood, 2),
                (6, Good::Wood, 2),
                (7, Good::Wood, 3),
                (8, Good::Wood, 3),
                (9, Good::Wood, 3),
                (10, Good::Wood, 4),
                (11, Good::Wood, 4),
                (12, Good::Wood, 4),
                (13, Good::Wood, 4),
                (14, Good::Wood, 4),
            ]
        );
        // Last effect: EndGameBonus with MostTotalVegetables.
        assert!(matches!(
            card.effects.last(),
            Some(CardEffect::EndGameBonus {
                rule: ScoreBonusRule::MostTotalVegetables
            })
        ));
        assert_eq!(card.effects.len(), 14);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    }

    fn e122_test_game() -> crate::model::Game {
        use crate::model::{Config, Game};
        let mut definitions: Vec<_> = verified_band_e_cards()
            .into_iter()
            .filter(|c| c.id == "E122")
            .collect();
        let mut seat0_hand = vec!["E122".to_owned()];
        let mut seat1_hand = Vec::new();
        for i in 0..14 {
            let id = format!("M_E122_{i}");
            // Give M_E122_0 a cost of 1 wood so we can verify "after paying its cost".
            let cost = if i == 0 {
                vec![(Good::Wood, 1)]
            } else {
                vec![]
            };
            definitions.push(CardDefinition {
                use_limit: None,
                id: id.clone(),
                kind: CardKind::MinorImprovement,
                cost,
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
            if i < 7 {
                seat0_hand.push(id);
            } else {
                seat1_hand.push(id);
            }
        }
        for i in 0..13 {
            let id = format!("O_E122_{i}");
            definitions.push(CardDefinition {
                use_limit: None,
                id: id.clone(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
            if i < 6 {
                seat0_hand.push(id);
            } else {
                seat1_hand.push(id);
            }
        }
        Game::with_cards_and_hands(
            Config {
                seed: 7, // round 1 reveals MajorImprovement
                ..Config::default()
            },
            CardSet { definitions },
            vec![seat0_hand, seat1_hand],
        )
        .unwrap()
    }

    #[test]
    fn e122_minor_improvement_pauses_after_cost_and_grants_wood_or_clay() {
        use crate::engine::{Action, Detail};
        use crate::harvest::SimpleHarvestDetails;
        use crate::pending::{GainOption, PendingKind, PendingResolution, Transition};

        let mut game = e122_test_game();
        game.public.players[0].supply.wood = 1;
        game.public.players[0].supply.clay = 0;

        // Play E122 itself: Occupation does NOT trigger E122.
        let t = game
            .apply_with_plans(
                Action {
                    space: Space::Lessons,
                    detail: Detail::PlayOccupation {
                        card_id: "E122".into(),
                    },
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .unwrap();
        assert_eq!(t, Transition::Completed);

        // Opponent acts.
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();

        // Seat 0 plays M_E122_0 (cost 1 wood): pauses AFTER paying cost!
        let t = game
            .apply_with_plans(
                Action {
                    space: Space::MeetingPlace,
                    detail: Detail::PlayMinor {
                        card_id: "M_E122_0".into(),
                    },
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .unwrap();
        match t {
            Transition::Paused(dec) => match &dec.kind {
                PendingKind::ChooseGain {
                    source_card,
                    options,
                } => {
                    assert_eq!(source_card, "E122");
                    assert_eq!(
                        options,
                        &vec![
                            GainOption {
                                good: Good::Wood,
                                amount: 1
                            },
                            GainOption {
                                good: Good::Clay,
                                amount: 1
                            },
                        ]
                    );
                }
                other => panic!("expected ChooseGain, got {other:?}"),
            },
            Transition::Completed => panic!("expected pause on E122"),
        }
        // Cost (1 wood) was already deducted before the pause.
        assert_eq!(game.public.players[0].supply.wood, 0);
        assert_eq!(game.public.players[0].supply.clay, 0);

        // Choose 1 wood.
        let done = game
            .resolve_pending_and_resume(PendingResolution::ChooseGain {
                chosen: GainOption {
                    good: Good::Wood,
                    amount: 1,
                },
            })
            .unwrap();
        assert_eq!(done, Transition::Completed);
        assert_eq!(game.public.players[0].supply.wood, 1);
        assert_eq!(game.public.players[0].supply.clay, 0);
    }

    #[test]
    fn e122_major_improvement_pauses_after_cost_and_survives_save_load() {
        use crate::engine::{Action, Detail};
        use crate::harvest::SimpleHarvestDetails;
        use crate::model::{Game, Improvement};
        use crate::pending::{GainOption, PendingKind, PendingResolution, Transition};

        let mut game = e122_test_game();
        game.public.players[0].supply.wood = 0;
        game.public.players[0].supply.clay = 2;

        // Play E122.
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "E122".into(),
            },
        })
        .unwrap();

        // Opponent plays a MinorImprovement: must NOT trigger seat 0's E122.
        let t = game
            .apply_with_plans(
                Action {
                    space: Space::MeetingPlace,
                    detail: Detail::PlayMinor {
                        card_id: "M_E122_7".into(),
                    },
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .unwrap();
        assert_eq!(t, Transition::Completed);

        // Seat 0 builds Fireplace2 (cost 2 clay): pauses AFTER paying 2 clay!
        let t = game
            .apply_with_plans(
                Action {
                    space: Space::MajorImprovement,
                    detail: Detail::Buy {
                        improvement: Improvement::Fireplace2,
                        instant_bake: 0,
                    },
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .unwrap();
        assert!(matches!(
            t,
            Transition::Paused(ref dec) if matches!(dec.kind, PendingKind::ChooseGain { .. })
        ));
        assert_eq!(game.public.players[0].supply.clay, 0);

        // Save/load mid-pause preserves state_hash and resolves cleanly to 1 clay.
        let saved = serde_json::to_string(&game).unwrap();
        let mut reloaded: Game = serde_json::from_str(&saved).unwrap();
        assert_eq!(reloaded.state_hash(), game.state_hash());

        let done = reloaded
            .resolve_pending_and_resume(PendingResolution::ChooseGain {
                chosen: GainOption {
                    good: Good::Clay,
                    amount: 1,
                },
            })
            .unwrap();
        assert_eq!(done, Transition::Completed);
        assert_eq!(reloaded.public.players[0].supply.clay, 1);
        assert_eq!(reloaded.public.players[0].supply.wood, 0);
    }
    fn e076_game() -> crate::model::Game {
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).expect("verified basic 2p card set");
        let e076 = verified_band_e_cards()
            .into_iter()
            .find(|c| c.id == "E076")
            .expect("E076 defined");
        set.definitions.push(e076);

        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "E076")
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

        let mut p0_hand = vec!["E076".to_owned()];
        p0_hand.extend(minors.iter().take(6).cloned());
        p0_hand.extend(occs.iter().take(7).cloned());

        let mut p1_hand = Vec::new();
        p1_hand.extend(minors.iter().skip(6).take(7).cloned());
        p1_hand.extend(occs.iter().skip(7).take(7).cloned());

        Game::with_cards_and_hands_with_start_player(
            Config {
                seed: 7, // round 1 reveals MajorImprovement as well as MeetingPlace
                ..Config::default()
            },
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .expect("valid 2p game with E076")
    }

    #[test]
    fn e076_card_definition() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E076").expect("E076 registered");
        assert_eq!(card.id, "E076");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(
            card.effects,
            vec![CardEffect::OnPlayReturnStablesForGood {
                max_stables: 3,
                good: Good::Wood,
                amount_per_stable: 3,
            }]
        );
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    }

    #[test]
    fn e076_return_zero_to_three_stables_for_wood() {
        use crate::engine::{Action, Detail};
        use crate::model::Space;

        for return_count in 0..=3usize {
            let mut game = e076_game();
            {
                let p = &mut game.public.players[0];
                p.farm[2].stable = true;
                p.farm[3].stable = true;
                p.farm[4].stable = true;
            }
            let wood_before = game.public.players[0].supply.wood;
            let action = Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinorChoice {
                    card_id: "E076".into(),
                    option: return_count,
                },
            };
            game.apply(action)
                .expect("E076 play with valid return count");

            let owner = &game.public.players[0];
            assert_eq!(owner.occupied_stables(), 3 - return_count);
            assert_eq!(owner.supply.wood, wood_before + (return_count as u32) * 3);
            assert!(owner.played_cards.iter().any(|c| c == "E076"));
            assert_eq!(game.public.workers_placed[0], 1);
        }
    }

    #[test]
    fn e076_zero_stables_and_invalid_choices_fail_closed() {
        use crate::engine::{Action, Detail};
        use crate::model::Space;

        // With 0 stables on board, returning 0 stables is legal and yields 0 wood.
        let mut game_zero = e076_game();
        let wood_before = game_zero.public.players[0].supply.wood;
        game_zero
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinorChoice {
                    card_id: "E076".into(),
                    option: 0,
                },
            })
            .expect("returning 0 stables with 0 on farm is legal");
        assert_eq!(game_zero.public.players[0].supply.wood, wood_before);
        assert_eq!(game_zero.public.players[0].occupied_stables(), 0);

        // Plain Detail::PlayMinor fails closed.
        let mut game_plain = e076_game();
        game_plain.public.players[0].farm[2].stable = true;
        assert!(game_plain
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "E076".into(),
                },
            })
            .is_err());

        // Returning more stables than built on farm fails closed.
        let mut game_too_many = e076_game();
        game_too_many.public.players[0].farm[2].stable = true;
        game_too_many.public.players[0].farm[3].stable = true;
        assert!(game_too_many
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinorChoice {
                    card_id: "E076".into(),
                    option: 3,
                },
            })
            .is_err());

        // Even with 4 stables on board, returning 4 exceeds the card's max of 3.
        let mut game_four = e076_game();
        for idx in [1, 2, 3, 4] {
            game_four.public.players[0].farm[idx].stable = true;
        }
        assert!(game_four
            .apply(Action {
                space: Space::MajorImprovement,
                detail: Detail::PlayMinorChoice {
                    card_id: "E076".into(),
                    option: 4,
                },
            })
            .is_err());

        // Returning 3 of 4 stables via MajorImprovement succeeds and leaves 1 stable.
        let wood_before_four = game_four.public.players[0].supply.wood;
        game_four
            .apply(Action {
                space: Space::MajorImprovement,
                detail: Detail::PlayMinorChoice {
                    card_id: "E076".into(),
                    option: 3,
                },
            })
            .expect("returning 3 of 4 stables via MajorImprovement succeeds");
        assert_eq!(game_four.public.players[0].occupied_stables(), 1);
        assert_eq!(
            game_four.public.players[0].supply.wood,
            wood_before_four + 9
        );
    }

    #[test]
    fn e076_prefers_unfenced_empty_stables_before_pasture_stables() {
        use crate::engine::{Action, Detail};
        use crate::model::{Animal, Pasture, Space};

        let mut game = e076_game();
        {
            let p = &mut game.public.players[0];
            p.farm[2].stable = true;
            p.farm[10].tile = Tile::Pasture { id: 0 };
            p.farm[10].stable = true;
            p.pastures.push(Pasture {
                id: 0,
                cells: vec![10],
                animal: Some(Animal::Sheep),
                quantity: 4,
            });
            p.fences = crate::model::pasture_border(&[10]);
        }
        let wood_before = game.public.players[0].supply.wood;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinorChoice {
                card_id: "E076".into(),
                option: 1,
            },
        })
        .expect("E076 returns unfenced empty stable");

        let owner = &game.public.players[0];
        assert_eq!(owner.supply.wood, wood_before + 3);
        assert!(!owner.farm[2].stable);
        assert!(owner.farm[10].stable);
        assert_eq!(owner.animal_count(Animal::Sheep), 4);
    }

    #[test]
    fn e147_livestock_driver_grants_non_cumulative_animal_by_fenced_stables_at_harvest() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Pasture, Tile};

        for seats in 2..=4 {
            assert_eq!(
                crate::cards::card_set_for_game(seats, true)
                    .definition("E147")
                    .is_some(),
                seats >= 3,
            );
        }
        let set = crate::cards::card_set_for_game(3, true);
        let mut hands = vec![vec!["E147".into()], vec![], vec![]];
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut available = set
                .definitions
                .iter()
                .filter(|c| c.id != "E147" && c.kind == kind);
            for (seat, hand) in hands.iter_mut().enumerate() {
                let occupied = usize::from(seat == 0 && kind == CardKind::Occupation);
                hand.extend(available.by_ref().take(7 - occupied).map(|c| c.id.clone()));
            }
        }

        let run_harvest = |fenced_stables: usize, unfenced_stable: bool| -> (u32, u32, u32) {
            let mut game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 3,
                    ..Config::default()
                },
                set.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            game.public.round = 4;
            for _ in 0..3 {
                let sp = game.hidden_round_deck.remove(0);
                game.public.revealed.push(sp);
            }
            for p in &mut game.public.players {
                p.supply.set(Good::Food, 10);
            }
            if fenced_stables > 0 {
                let cells: Vec<usize> = (1..=fenced_stables).collect();
                for &c in &cells {
                    game.public.players[0].farm[c].tile = Tile::Pasture { id: 0 };
                    game.public.players[0].farm[c].stable = true;
                }
                game.public.players[0].fences = crate::model::pasture_border(&cells);
                game.public.players[0].pastures.push(Pasture {
                    id: 0,
                    cells,
                    animal: None,
                    quantity: 0,
                });
            }
            if unfenced_stable {
                game.public.players[0].farm[11].stable = true;
            }
            game.apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "E147".into(),
                },
            })
            .expect("playing E147 succeeds");
            for sp in [
                Space::ClayPit,
                Space::Forest,
                Space::Fishing,
                Space::ReedBank,
                Space::DayLaborer,
            ] {
                game.apply(Action {
                    space: sp,
                    detail: Detail::None,
                })
                .unwrap();
            }
            let p0 = &game.public.players[0];
            (
                p0.animal_count(Animal::Sheep),
                p0.animal_count(Animal::Boar),
                p0.animal_count(Animal::Cattle),
            )
        };

        assert_eq!(run_harvest(0, true), (0, 0, 0));
        assert_eq!(run_harvest(1, true), (1, 0, 0));
        assert_eq!(run_harvest(2, false), (0, 1, 0));
        assert_eq!(run_harvest(3, false), (0, 0, 1));
    }

    #[test]
    fn e083_gains_sheep_when_an_unfenced_stable_has_no_animal() {
        use crate::card_events::{apply_breeding_phase_start_grants, breeding_phase_start_grants};
        use crate::model::Animal;

        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E083".into());
        // An unfenced stable (stable on an Empty cell) without an animal.
        p.farm[14].stable = true;
        // farm[14] defaults to Tile::Empty and stable_animal None.

        // Condition holds at breeding-phase start -> one sheep grant.
        let grants = breeding_phase_start_grants(&set, std::slice::from_ref(&p));
        assert_eq!(grants, vec![(0, Animal::Sheep, 1)]);

        // Place the granted sheep: it lands in the empty unfenced stable.
        let mut players = vec![p];
        apply_breeding_phase_start_grants(&mut players, &grants).unwrap();
        assert_eq!(
            players[0].farm[14].stable_animal,
            Some(Animal::Sheep),
            "the gained sheep fills the empty unfenced stable"
        );
    }

    #[test]
    fn e083_does_not_fire_for_a_fenced_stable() {
        use crate::card_events::breeding_phase_start_grants;
        use crate::model::{Animal, Pasture};

        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E083".into());
        // A fenced stable: stable on a Pasture cell (inside a fence), empty.
        p.pastures.push(Pasture {
            id: 0,
            cells: vec![14],
            animal: None,
            quantity: 0,
        });
        p.farm[14].tile = Tile::Pasture { id: 0 };
        p.farm[14].stable = true;
        // No unfenced empty stable exists -> no grant.
        let grants = breeding_phase_start_grants(&set, std::slice::from_ref(&p));
        assert!(
            grants.is_empty(),
            "a fenced stable does not qualify; expected no grant, got {grants:?}"
        );
        // Sanity: the pasture itself has no animal either, so the only
        // disqualifier is the stable being fenced.
        assert_eq!(p.animal_count(Animal::Sheep), 0);
    }

    #[test]
    fn e083_does_not_fire_when_the_unfenced_stable_is_occupied() {
        use crate::card_events::breeding_phase_start_grants;
        use crate::model::Animal;

        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E083".into());
        // An unfenced stable that already holds an animal.
        p.farm[14].stable = true;
        p.farm[14].stable_animal = Some(Animal::Sheep);
        let grants = breeding_phase_start_grants(&set, std::slice::from_ref(&p));
        assert!(
            grants.is_empty(),
            "an occupied unfenced stable does not qualify; expected no grant, got {grants:?}"
        );
    }

    #[test]
    fn e083_registered_with_printed_cost_and_absent_from_two_player_preset() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E083").expect("E083 is in band E");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        // Like the other band E cards, E083 stays out of the verified
        // two-player preset (it is an experimental-pool card).
        let preset = verified_basic_card_set(2).unwrap();
        assert!(
            preset.definition("E083").is_none(),
            "E083 must stay out of the A/B two-player preset"
        );
    }

    #[test]
    fn e083_gained_sheep_fills_a_pasture_before_an_empty_stable() {
        use crate::card_events::{apply_breeding_phase_start_grants, breeding_phase_start_grants};
        use crate::model::{Animal, Pasture};

        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E083".into());
        // A sheep pasture with one sheep and spare capacity (capacity is
        // 2 for a one-cell pasture without a stable).
        p.pastures.push(Pasture {
            id: 0,
            cells: vec![13],
            animal: Some(Animal::Sheep),
            quantity: 1,
        });
        p.farm[13].tile = Tile::Pasture { id: 0 };
        // AND an empty unfenced stable (the condition would also be satisfied
        // by this alone). The gained sheep must prefer the pasture.
        p.farm[14].stable = true;

        let grants = breeding_phase_start_grants(&set, std::slice::from_ref(&p));
        assert_eq!(grants, vec![(0, Animal::Sheep, 1)]);

        let mut players = vec![p];
        apply_breeding_phase_start_grants(&mut players, &grants).unwrap();
        // The pasture gained the sheep (1 -> 2); the empty stable stays empty.
        assert_eq!(players[0].pastures[0].quantity, 2);
        assert_eq!(players[0].pastures[0].animal, Some(Animal::Sheep));
        assert_eq!(
            players[0].farm[14].stable_animal, None,
            "the stable is only a fallback destination"
        );
    }

    #[test]
    fn e083_fires_every_harvest_while_the_condition_holds() {
        use crate::card_events::{apply_breeding_phase_start_grants, breeding_phase_start_grants};
        use crate::model::Animal;

        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("E083".into());
        // Two empty unfenced stables so the condition survives the first
        // placement (the first sheep fills one stable, the second still
        // leaves the other empty for the next harvest's condition check).
        players[0].farm[13].stable = true;
        players[0].farm[14].stable = true;

        // First harvest: condition holds (two empty stables) -> sheep into
        // the first empty stable.
        let g1 = breeding_phase_start_grants(&set, &players);
        assert_eq!(g1, vec![(0, Animal::Sheep, 1)]);
        apply_breeding_phase_start_grants(&mut players, &g1).unwrap();
        assert_eq!(players[0].animal_count(Animal::Sheep), 1);

        // Second harvest: one stable is now occupied, but the other is still
        // empty, so the condition still holds -> a second sheep.
        let g2 = breeding_phase_start_grants(&set, &players);
        assert_eq!(g2, vec![(0, Animal::Sheep, 1)]);
        apply_breeding_phase_start_grants(&mut players, &g2).unwrap();
        assert_eq!(players[0].animal_count(Animal::Sheep), 2);

        // Third harvest: both unfenced stables are occupied -> no grant.
        let g3 = breeding_phase_start_grants(&set, &players);
        assert!(g3.is_empty(), "no empty unfenced stable left -> no grant");
    }

    fn issue_1646_game() -> crate::model::Game {
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).expect("verified basic 2p card set");
        for cid in ["E065", "E145", "E157"] {
            let def = verified_band_e_cards()
                .into_iter()
                .find(|c| c.id == cid)
                .expect("target card defined");
            set.definitions.push(def);
        }
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "E065")
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != "E145" && c.id != "E157")
            .map(|c| c.id.clone())
            .collect();
        let mut hand0 = vec!["E065".to_owned(), "E145".to_owned(), "E157".to_owned()];
        hand0.extend(minors.iter().take(6).cloned());
        hand0.extend(occs.iter().take(5).cloned());
        let mut hand1 = Vec::new();
        hand1.extend(minors.iter().skip(6).take(7).cloned());
        hand1.extend(occs.iter().skip(5).take(7).cloned());
        Game::with_cards_and_hands(Config::default(), set, vec![hand0, hand1])
            .expect("game created")
    }

    #[test]
    fn e065_almsbag_grants_grain_per_two_completed_rounds_and_requires_zero_occs() {
        use crate::engine::{Action, Detail};
        use crate::model::Space;

        let mut g1 = issue_1646_game();
        g1.public.round = 1;
        g1.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E065".into(),
            },
        })
        .expect("E065 playable in round 1 with 0 occs");
        assert_eq!(g1.public.players[0].supply.grain, 0);

        let mut g5 = issue_1646_game();
        g5.public.round = 5;
        g5.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E065".into(),
            },
        })
        .expect("E065 playable in round 5 with 0 occs");
        assert_eq!(g5.public.players[0].supply.grain, 2);

        let mut g_occ = issue_1646_game();
        let occ_id = g_occ
            .card_set
            .definitions
            .iter()
            .find(|c| c.kind == CardKind::Occupation && c.id != "E145" && c.id != "E157")
            .unwrap()
            .id
            .clone();
        g_occ.public.players[0].played_cards.push(occ_id);
        assert!(g_occ
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "E065".into(),
                },
            })
            .is_err());
    }

    #[test]
    fn e145_parvenu_doubles_chosen_clay_or_reed_up_to_round_7() {
        use crate::engine::{Action, Detail};
        use crate::model::Space;

        let mut g = issue_1646_game();
        g.public.round = 4;
        g.public.players[0].supply.clay = 3;
        g.public.players[0].supply.reed = 2;
        assert!(g
            .apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "E145".into(),
                },
            })
            .is_err());

        g.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupationChoice {
                card_id: "E145".into(),
                option: 0,
            },
        })
        .expect("E145 doubles clay");
        assert_eq!(g.public.players[0].supply.clay, 6);
        assert_eq!(g.public.players[0].supply.reed, 2);

        let mut g_late = issue_1646_game();
        g_late.public.round = 8;
        g_late.public.players[0].supply.clay = 3;
        g_late
            .apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "E145".into(),
                },
            })
            .expect("E145 in round 8 grants nothing");
        assert_eq!(g_late.public.players[0].supply.clay, 3);
    }

    #[test]
    fn e157_usufructuary_gains_food_per_other_occ_capped_at_7_only_if_first_own() {
        use crate::engine::{Action, Detail};
        use crate::model::Space;

        let mut g = issue_1646_game();
        let other_occs: Vec<String> = g
            .card_set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != "E145" && c.id != "E157")
            .take(8)
            .map(|c| c.id.clone())
            .collect();
        g.public.players[1]
            .played_cards
            .extend(other_occs[..2].iter().cloned());
        let food_before = g.public.players[0].supply.food;
        g.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "E157".into(),
            },
        })
        .expect("E157 playable as first occ");
        assert_eq!(g.public.players[0].supply.food, food_before + 2);

        let mut g_second = issue_1646_game();
        g_second.public.players[0]
            .played_cards
            .push(other_occs[0].clone());
        g_second.public.players[1]
            .played_cards
            .extend(other_occs[1..3].iter().cloned());
        g_second.public.players[0].supply.food = 5;
        g_second
            .apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "E157".into(),
                },
            })
            .expect("E157 playable as second occ");
        // Fee 1 food paid for 2nd occupation, 0 food gained.
        assert_eq!(g_second.public.players[0].supply.food, 4);

        let mut g_cap = issue_1646_game();
        g_cap.public.players[1]
            .played_cards
            .extend(other_occs.iter().cloned());
        let cap_food_before = g_cap.public.players[0].supply.food;
        g_cap
            .apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "E157".into(),
                },
            })
            .expect("E157 capped at 7");
        assert_eq!(g_cap.public.players[0].supply.food, cap_food_before + 7);
    }
    #[test]
    fn e046_water_lily_pond_and_e041_muddy_water_round_space_deliveries() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).unwrap();
        for cid in ["E046", "E041"] {
            let def = verified_band_e_cards()
                .into_iter()
                .find(|c| c.id == cid)
                .unwrap();
            set.definitions.push(def);
        }
        set.definitions
            .sort_by_key(|card| !matches!(card.id.as_str(), "E046" | "E041"));
        // Dummy cards to satisfy prerequisites: E041 needs 5 cards in front,
        // E046 needs exactly 2 occupations in front.
        for i in 0..3 {
            set.definitions.push(CardDefinition {
                use_limit: None,
                id: format!("TEST_MI_{i}"),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
        }
        for i in 0..2 {
            set.definitions.push(CardDefinition {
                use_limit: None,
                id: format!("TEST_OCC_{i}"),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
        }
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut cards = set
                .definitions
                .iter()
                .filter(|c| c.kind == kind && !c.id.starts_with("TEST_"));
            for hand in &mut hands {
                hand.extend(cards.by_ref().take(7).map(|c| c.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 0,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        game.cards.undealt.retain(|id| !id.starts_with("TEST_"));
        game.public.players[0].played_cards.extend(
            [
                "TEST_MI_0",
                "TEST_MI_1",
                "TEST_MI_2",
                "TEST_OCC_0",
                "TEST_OCC_1",
            ]
            .iter()
            .map(|s| s.to_string()),
        );
        let food_before = game.public.players[0].supply.food;

        // Round 1: seat 0 plays E041 (places food on R2, clay on R4, ...).
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E041".into(),
            },
        })
        .unwrap();
        for sp in [Space::Forest, Space::ReedBank, Space::ClayPit] {
            game.apply(Action {
                space: sp,
                detail: Detail::None,
            })
            .unwrap();
        }
        // Round 2 start: E041 delivers 1 food on even round 2.
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.players[0].supply.food, food_before + 1);
        assert_eq!(game.public.players[0].supply.clay, 0);

        // Round 2: seat 0 plays E046 (places 1 food on R3 and R4).
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E046".into(),
            },
        })
        .unwrap();
        for sp in [Space::Forest, Space::ReedBank, Space::ClayPit] {
            game.apply(Action {
                space: sp,
                detail: Detail::None,
            })
            .unwrap();
        }
        // Round 3 start: E046 delivers +1 food (E041 skips odd round 3).
        assert_eq!(game.public.round, 3);
        assert_eq!(game.public.players[0].supply.food, food_before + 2);
        assert_eq!(game.public.players[0].supply.clay, 0);

        // Finish Round 3 -> Round 4 start: E046 delivers +1 food, E041 delivers +1 clay.
        for sp in [
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::Fishing,
        ] {
            game.apply(Action {
                space: sp,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert_eq!(game.public.round, 4);
        assert_eq!(game.public.players[0].supply.food, food_before + 3);
        assert_eq!(game.public.players[0].supply.clay, 1);
    }

    #[test]
    fn e066_barn_shed_grants_grain_only_when_other_player_uses_forest() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).unwrap();
        let def = verified_band_e_cards()
            .into_iter()
            .find(|c| c.id == "E066")
            .unwrap();
        set.definitions.push(def);
        set.definitions.sort_by_key(|card| card.id != "E066");
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut cards = set.definitions.iter().filter(|c| c.kind == kind);
            for hand in &mut hands {
                hand.extend(cards.by_ref().take(7).map(|c| c.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 0,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();

        // Seat 0 already has E066 in play.
        game.cards.hands[0].retain(|id| id != "E066");
        game.public.players[0].played_cards.push("E066".into());

        // Round 1: seat 0 uses Forest -> own use does NOT trigger E066 in 2p.
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.grain, 0);

        // Seat 1 uses ClayPit -> wrong space, no grain.
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.grain, 0);

        // Finish Round 1.
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.round, 2);

        // Round 2: seat 0 takes DayLaborer, then seat 1 uses Forest -> seat 0 gains +1 grain.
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
        assert_eq!(game.public.players[0].supply.grain, 1);
        assert_eq!(game.public.players[1].supply.grain, 0);
    }

    #[test]
    fn e066_pays_once_across_a_forest_order_pause_and_harvest() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Space};
        use crate::pending::{PendingKind, PendingResolution, Transition};

        let set = card_set_for_game(2, true);
        // A real deal: three occupations and 2 wood for the owner, two Forest triggers for the actor.
        let mut hands = vec![Vec::new(), Vec::new()];
        for (kind, owner, actor) in [
            (
                CardKind::Occupation,
                vec!["D100", "A085", "E098"],
                vec!["B121"],
            ),
            (CardKind::MinorImprovement, vec!["E066"], vec!["A042"]),
        ] {
            let mut extra = set
                .definitions
                .iter()
                .filter(|d| {
                    d.kind == kind
                        && !owner.contains(&d.id.as_str())
                        && !actor.contains(&d.id.as_str())
                })
                .map(|d| d.id.as_str());
            for (hand, priority) in hands.iter_mut().zip([&owner, &actor]) {
                hand.extend(
                    priority
                        .iter()
                        .copied()
                        .chain(extra.by_ref())
                        .take(7)
                        .map(str::to_owned),
                );
            }
        }
        let mut g = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 1,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        let take = |space| Action {
            space,
            detail: Detail::None,
        };
        let lesson = |card: &str| Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: card.into(),
            },
        };
        let minor = |card: &str| Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: card.into(),
            },
        };
        // R2: the actor buys A042. R3: the owner takes starting player back.
        // R4: the last worker uses Forest with A042 and B121 in play.
        let sequence = [
            lesson("D100"),
            take(Space::ClayPit),
            take(Space::Forest),
            take(Space::DayLaborer),
            lesson("A085"),
            take(Space::ClayPit),
            take(Space::DayLaborer),
            minor("A042"),
            lesson("B121"),
            take(Space::MeetingPlace),
            take(Space::ReedBank),
            take(Space::Fishing),
            lesson("E098"),
            take(Space::DayLaborer),
            minor("E066"),
        ];
        for (step, a) in sequence.into_iter().enumerate() {
            g.apply(a).unwrap_or_else(|e| panic!("step {step}: {e}"));
        }
        assert_eq!(g.public.round, 4);
        assert_eq!(g.public.active_player, 1);
        assert_eq!(g.public.players[0].supply.grain, 0);
        let Transition::Paused(order) = g.apply_with_decisions(take(Space::Forest)).unwrap() else {
            panic!("no order");
        };
        let PendingKind::ChooseTriggerOrder { triggers, .. } = order.kind else {
            panic!("wrong decision");
        };
        assert_eq!(triggers.len(), 2);
        let saved = g.save_json().unwrap();
        assert_eq!(g.public.players[0].supply.grain, 1);
        for chosen_order in [vec![0, 1], vec![1, 0]] {
            let mut game = Game::load_json(&saved).unwrap();
            assert_eq!(
                game.resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
                    chosen_order
                })
                .unwrap(),
                Transition::Completed
            );
            assert_eq!(game.public.round, 5);
            let end = game.save_json().unwrap();
            assert_eq!(Game::load_json(&end).unwrap().save_json().unwrap(), end);
            assert_eq!(game.public.players[0].supply.grain, 1);
            assert_eq!(game.public.players[1].supply.grain, 0);
        }
    }

    #[test]
    fn e144_wares_salesman_triggers_on_major_improvement_building_resource_converter() {
        let mut set = verified_basic_card_set(2).unwrap();
        for c in verified_band_e_cards() {
            if c.id == "E144" {
                set.definitions.push(c);
            }
        }
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != "E144")
            .map(|c| c.id.clone())
            .collect();
        let mut p0_hand = minors[..7].to_vec();
        p0_hand.extend(occs[..7].iter().cloned());
        let mut p1_hand = minors[7..14].to_vec();
        p1_hand.extend(occs[7..14].iter().cloned());
        let mut game = crate::Game::with_cards_and_hands_with_start_player(
            crate::model::Config {
                players: 2,
                seed: 144,
                ..crate::model::Config::default()
            },
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .expect("init game");
        if !game
            .public
            .revealed
            .contains(&crate::model::RoundCard::MajorImprovement)
        {
            let pos = game
                .hidden_round_deck
                .iter()
                .position(|&s| s == crate::model::RoundCard::MajorImprovement)
                .unwrap();
            std::mem::swap(
                &mut game.public.revealed[0],
                &mut game.hidden_round_deck[pos],
            );
        }
        // Seat 1 owns E144; Seat 0 buys Joinery (Wood -> Food).
        game.cards.undealt.retain(|id| id != "E144");
        game.public.players[1].played_cards.push("E144".into());
        if let Err(e) = game
            .cards
            .validate_location_invariant(&game.card_set, &game.public.players)
        {
            let mut seen = std::collections::BTreeSet::new();
            let mut bad = Vec::new();
            for (zone, id) in game
                .cards
                .undealt
                .iter()
                .map(|s| ("undealt", s))
                .chain(game.cards.hands.iter().flatten().map(|s| ("hand", s)))
                .chain(
                    game.public
                        .players
                        .iter()
                        .flat_map(|p| p.played_cards.iter().map(|s| ("played", s))),
                )
            {
                if game.card_set.definition(id).is_none() {
                    bad.push(format!("unknown:{zone}:{id}"));
                } else if !seen.insert(id.as_str()) {
                    bad.push(format!("dup:{zone}:{id}"));
                }
            }
            panic!(
                "pre-apply validate_location_invariant failed: {e}; bad={bad:?}; has_e144={}",
                game.card_set.definition("E144").is_some()
            );
        }
        game.public.players[0].supply.wood = 2;
        game.public.players[0].supply.stone = 2;
        let p1_wood_before = game.public.players[1].supply.wood;
        let p1_reed_before = game.public.players[1].supply.reed;

        game.apply(crate::engine::Action {
            space: Space::MajorImprovement,
            detail: crate::engine::Detail::Buy {
                improvement: crate::model::Improvement::Joinery,
                instant_bake: 0,
            },
        })
        .expect("seat 0 buys Joinery");

        assert_eq!(game.public.players[1].supply.wood, p1_wood_before + 1);
        assert_eq!(game.public.players[1].supply.reed, p1_reed_before + 1);
    }

    #[test]
    fn e144_wares_salesman_triggers_on_card_converting_building_resource_to_food() {
        let mut set = verified_basic_card_set(2).unwrap();
        for c in verified_band_e_cards() {
            if c.id == "E144" {
                set.definitions.push(c);
            }
        }
        // Synthetic converter card (Clay -> Food) to verify card-play hook.
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "TEST_CLAY_CONV".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayExchange {
                give: vec![crate::cards::ExchangeResource::Good(Good::Clay)],
                receive: vec![crate::cards::ExchangeResource::Good(Good::Food)],
                give_is_cost: true,
                optional: true,
                cap: Some(1),
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        let mut players = vec![
            crate::model::Player::new(0, 2),
            crate::model::Player::new(1, 3),
        ];
        players[1].played_cards.push("E144".into());
        let goods = crate::card_events::building_resources_converted_to_food_by_card(
            set.definition("TEST_CLAY_CONV").unwrap(),
        );
        assert_eq!(goods, vec![Good::Clay]);
        crate::card_events::trigger_wares_salesman_for_building_resources(
            &mut players,
            &set,
            &goods,
            None,
        );
        assert_eq!(players[1].supply.clay, 1);
        assert_eq!(players[1].supply.reed, 1);
    }

    /// Two-player game with seat 1 owning E144 and seat 0 free to build a
    /// major improvement on the Major Improvement space (the round card is
    /// forced open). p1's building-resource supplies start at 0.
    fn e144_major_build_game() -> crate::model::Game {
        let mut set = verified_basic_card_set(2).unwrap();
        for c in verified_band_e_cards() {
            if c.id == "E144" {
                set.definitions.push(c);
            }
        }
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != "E144")
            .map(|c| c.id.clone())
            .collect();
        let mut p0_hand = minors[..7].to_vec();
        p0_hand.extend(occs[..7].iter().cloned());
        let mut p1_hand = minors[7..14].to_vec();
        p1_hand.extend(occs[7..14].iter().cloned());
        let mut game = crate::Game::with_cards_and_hands_with_start_player(
            crate::model::Config {
                players: 2,
                seed: 144,
                ..crate::model::Config::default()
            },
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .expect("init game");
        if !game
            .public
            .revealed
            .contains(&crate::model::RoundCard::MajorImprovement)
        {
            let pos = game
                .hidden_round_deck
                .iter()
                .position(|&s| s == crate::model::RoundCard::MajorImprovement)
                .unwrap();
            std::mem::swap(
                &mut game.public.revealed[0],
                &mut game.hidden_round_deck[pos],
            );
        }
        game.cards.undealt.retain(|id| id != "E144");
        game.public.players[1].played_cards.push("E144".into());
        // Cover every improvement cost (Well costs 1 wood + 4 stone).
        let p0 = &mut game.public.players[0];
        p0.supply.wood = 10;
        p0.supply.stone = 10;
        game
    }

    #[test]
    fn e144_c055_each_resource_resumes_from_the_same_save() {
        use crate::engine::{Action, Detail};
        use crate::model::{Good, Space};
        use crate::pending::{GainOption, PendingResolution, Transition};

        let set = crate::cards::card_set_for_game(3, true);
        let mut occupations = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation && card.id != "E144")
            .map(|card| card.id.clone());
        let mut minors = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "C055")
            .map(|card| card.id.clone());
        let hands = (0..3)
            .map(|seat| {
                let mut hand = Vec::new();
                if seat == 0 {
                    hand.push("E144".to_owned());
                }
                hand.extend(occupations.by_ref().take(7 - hand.len()));
                if seat == 1 {
                    hand.push("C055".to_owned());
                }
                hand.extend(minors.by_ref().take(14 - hand.len()));
                hand
            })
            .collect();
        let mut game = crate::Game::with_cards_and_hands_with_start_player(
            crate::model::Config {
                seed: 2465,
                players: 3,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        for (space, detail) in [
            (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "E144".into(),
                },
            ),
            (Space::ClayPit, Detail::None),
            (Space::Fishing, Detail::None),
            (Space::DayLaborer, Detail::None),
            (Space::ReedBank, Detail::None),
            (Space::Forest, Detail::None),
            (Space::GrainSeeds, Detail::None),
        ] {
            game.apply(Action { space, detail }).unwrap();
        }
        assert_eq!(game.public.active_player, 1);
        let before = game.public.players[0].supply.clone();
        let action = Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C055".into(),
            },
        };
        let Transition::Paused(offer) = game.apply_with_decisions(action).unwrap() else {
            panic!("expected E144 choice");
        };
        assert_eq!(offer.player, 0);
        let paused = game.save_json().unwrap();
        for good in [Good::Wood, Good::Clay, Good::Stone] {
            let mut resumed = crate::Game::load_json(&paused).unwrap();
            let answer = PendingResolution::ChooseGain {
                chosen: GainOption { good, amount: 1 },
            };
            assert!(matches!(
                resumed.resolve_pending_and_resume(answer).unwrap(),
                Transition::Completed
            ));
            let mut expected = before.clone();
            expected.set(good, expected.get(good) + 1);
            expected.reed += 1;
            assert_eq!(resumed.public.players[0].supply, expected);
            let saved = resumed.save_json().unwrap();
            let replay = crate::Game::load_json(&saved).unwrap();
            assert_eq!(replay.save_json().unwrap(), saved);
        }
    }

    #[test]
    fn e144_converter_builds_complete_without_a_choice() {
        use crate::engine::{Action, Detail};
        use crate::model::{Good, Improvement, Space};

        for (improvement, good) in [
            (Improvement::Joinery, Good::Wood),
            (Improvement::Pottery, Good::Clay),
            (Improvement::Basketry, Good::Reed),
        ] {
            let mut game = e144_major_build_game();
            game.public.players[0].supply.set(good, 10);
            let mut expected = game.public.players[1].supply.clone();
            expected.set(good, expected.get(good) + 1);
            expected.reed += 1;
            let action = Action {
                space: Space::MajorImprovement,
                detail: Detail::BuyDetailed {
                    improvement,
                    instant_baking: vec![],
                },
            };
            assert!(matches!(
                game.apply_with_decisions(action).unwrap(),
                crate::pending::Transition::Completed
            ));
            assert_eq!(game.public.players[1].supply, expected);
        }
    }

    /// Building Joinery through the UI's purchase path (`Detail::BuyWithMode`,
    /// `web/index.html` calls `game.apply()` with `purchaseMode`) must count
    /// as a build for E144 — PR #954's dispatch loop covered `Detail::Buy`
    /// only. Regression test for the "build via buy" trigger gap.
    #[test]
    fn e144_wares_salesman_triggers_on_major_build_via_buy_with_mode() {
        let mut game = e144_major_build_game();
        game.apply(crate::engine::Action {
            space: Space::MajorImprovement,
            detail: crate::engine::Detail::BuyWithMode {
                improvement: crate::model::Improvement::Joinery,
                instant_baking: vec![],
                mode: crate::engine::PurchaseMode::Pay,
            },
        })
        .expect("BuyWithMode work should resolve without a pause");
        let players = &game.public.players;
        assert_eq!(players[1].supply.wood, 1);
        assert_eq!(players[1].supply.clay, 0);
        assert_eq!(players[1].supply.reed, 1);
    }

    /// The stock-purchase dispatch (`Detail::BuyDetailed`) is the third build
    /// shape on the Major Improvement space and must trigger E144 too.
    #[test]
    fn e144_wares_salesman_triggers_on_major_build_via_buy_detailed() {
        let mut game = e144_major_build_game();
        game.apply(crate::engine::Action {
            space: Space::MajorImprovement,
            detail: crate::engine::Detail::BuyDetailed {
                improvement: crate::model::Improvement::Joinery,
                instant_baking: vec![],
            },
        })
        .expect("BuyDetailed work should resolve without a pause");
        let players = &game.public.players;
        assert_eq!(players[1].supply.wood, 1);
        assert_eq!(players[1].supply.clay, 0);
        assert_eq!(players[1].supply.reed, 1);
    }

    /// Building a major improvement that does NOT convert a building resource
    /// to food (Well) grants E144 nothing: the printed card triggers per build
    /// of a converting card, not per build in general.
    #[test]
    fn e144_wares_salesman_ignores_non_converter_major_build() {
        let mut game = e144_major_build_game();
        game.apply(crate::engine::Action {
            space: Space::MajorImprovement,
            detail: crate::engine::Detail::Buy {
                improvement: crate::model::Improvement::Well,
                instant_bake: 0,
            },
        })
        .expect("non-converter build should resolve");
        let p1 = &game.public.players[1];
        assert_eq!(p1.supply.wood, 0);
        assert_eq!(p1.supply.clay, 0);
        assert_eq!(p1.supply.reed, 0);
        assert_eq!(p1.supply.stone, 0);
    }

    /// The printed trigger set ("a card that converts building resources to
    /// food is played or built") against the BGA-qualifying cards defined on
    /// `main` (PR #953 candidate audit). PR #954's scan covered A108, C055,
    /// C139, D108, E153; the cards below were missing and are covered since
    /// this change. C054 露店 stays out of scope (PR #953's exclusion).
    #[test]
    fn e144_qualifying_converter_card_scan_matrix() {
        fn scan(id: &str) -> Vec<Good> {
            let definitions: Vec<crate::cards::CardDefinition> = [
                verified_band_a_cards(),
                verified_band_b_cards(),
                verified_b_afterworker_simple_cards(),
                verified_band_c_cards(),
                verified_band_d_cards(),
                verified_band_e_cards(),
            ]
            .concat();
            let card = definitions
                .iter()
                .find(|c| c.id == id)
                .unwrap_or_else(|| panic!("{id} missing from verified pools"));
            crate::card_events::building_resources_converted_to_food_by_card(card)
        }
        // Coverage gap fixed here (shape effect -> one building resource).
        assert_eq!(scan("A034"), vec![Good::Wood]); // 剪定ばさみ
        assert_eq!(scan("A138"), vec![Good::Wood]); // 建築用品店
        assert_eq!(scan("B053"), vec![Good::Wood, Good::Stone]); // 林業局
        assert_eq!(scan("B109"), vec![Good::Wood]); // 屋根ふき職人
        assert_eq!(scan("D046"), vec![Good::Reed]); // 葦細工師
                                                    // Already covered by PR #954's scan (kept as a matrix guard).
        assert_eq!(scan("A108"), vec![Good::Wood]); // 建築資材置き場
        assert_eq!(scan("C055"), vec![Good::Wood, Good::Clay, Good::Stone]); // 救貧院
        assert_eq!(scan("C139"), vec![Good::Reed]); // 葦採取
        assert_eq!(scan("D108"), vec![Good::Stone]); // 石切所
        assert_eq!(scan("E153"), vec![Good::Stone]); // 石工
                                                     // A non-converter card scans empty (scope boundary; C054 露店's
                                                     // exclusion per PR #953 is the same kind of boundary).
        assert!(scan("E144").is_empty());
    }

    // E082 不当利得 (Profiteering) tests
    // Spec: E082-on-play-food / E082-exchange-on-day-laborer

    /// Two-player game with E082 in seat 0's hand plus filler cards so the
    /// deal validation passes (7 minors + 7 occupations per seat).
    fn e082_test_game() -> crate::model::Game {
        let mut definitions: Vec<_> = verified_band_e_cards()
            .into_iter()
            .filter(|c| c.id == "E082")
            .collect();
        let mut seat0_hand = vec!["E082".to_owned()];
        let mut seat1_hand = Vec::new();
        for i in 0..13 {
            let id = format!("M_E082_{i}");
            definitions.push(CardDefinition {
                use_limit: None,
                id: id.clone(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
            if i < 6 {
                seat0_hand.push(id);
            } else {
                seat1_hand.push(id);
            }
        }
        for i in 0..14 {
            let id = format!("O_E082_{i}");
            definitions.push(CardDefinition {
                use_limit: None,
                id: id.clone(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
            if i < 7 {
                seat0_hand.push(id);
            } else {
                seat1_hand.push(id);
            }
        }
        crate::model::Game::with_cards_and_hands_with_start_player(
            crate::model::Config {
                players: 2,
                seed: 7,
                ..crate::model::Config::default()
            },
            CardSet { definitions },
            vec![seat0_hand, seat1_hand],
            0,
        )
        .unwrap()
    }

    /// E082 definition pins, and the contract's `E082-on-play-food` case
    /// through the real engine play path: playing the card grants 1 food and
    /// makes the post-Day-Laborer exchange rule active for the owner.
    #[test]
    fn e082_on_play_grants_one_food_and_registers_the_exchange_rule() {
        use crate::engine::{Action, Detail};
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E082").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(
            card.effects,
            vec![CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 1,
            }]
        );
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);

        let mut game = e082_test_game();
        let base_food = game.public.players[0].supply.food;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E082".into(),
            },
        })
        .unwrap();
        // On play: +1 food (MeetingPlace holds no food in round 1).
        assert_eq!(game.public.players[0].supply.food, base_food + 1);
        // The card stays in the played area (no pass-left printed).
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "E082"));
        // The canonical Profiteering exchange rule is registered exactly once.
        assert_eq!(
            game.public.players[0]
                .special_ops
                .post_space_building_exchanges,
            vec![
                crate::card_special_ops::PostSpaceBuildingResourceExchangeRule::profiteering_e082()
            ]
        );
        // The opponent has no rule: the exchange is owner-only.
        assert!(game.public.players[1]
            .special_ops
            .post_space_building_exchanges
            .is_empty());
    }

    /// Contract's `E082-exchange-on-day-laborer` case through the real
    /// engine: after the owner uses Day Laborer, they may exchange 1 clay
    /// for 1 wood via the special-ops API (`clay 1 -> clay 0 / wood 1`).
    #[test]
    fn e082_exchange_after_day_laborer_swaps_one_building_resource() {
        use crate::card_special_ops::BuildingResourceExchangeChoice;
        use crate::engine::{Action, Detail};

        let mut game = e082_test_game();
        // Seat 0 plays E082 (no printed cost; MeetingPlace holds no food in round 1).
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E082".into(),
            },
        })
        .unwrap();
        // Opponent acts so the turn comes back to seat 0 (Grain Seeds pays
        // no food, so the seat-0 supplies stay exact).
        game.apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .unwrap();
        // Seat 0 uses Day Laborer (+2 food), then exchanges 1 clay for 1 wood.
        game.public.players[0].supply.clay = 1;
        let food_before_laborer = game.public.players[0].supply.food;
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.food, food_before_laborer + 2);
        let applied = game
            .apply_post_space_building_exchanges(
                0,
                Space::DayLaborer,
                &[BuildingResourceExchangeChoice {
                    card_id: "E082".into(),
                    give: Good::Clay,
                    receive: Good::Wood,
                }],
            )
            .unwrap();
        assert_eq!(applied.len(), 1);
        assert_eq!(game.public.players[0].supply.clay, 0);
        assert_eq!(game.public.players[0].supply.wood, 1);

        // Without the rule the exchange is refused and nothing changes.
        assert!(game
            .apply_post_space_building_exchanges(
                1,
                Space::DayLaborer,
                &[BuildingResourceExchangeChoice {
                    card_id: "E082".into(),
                    give: Good::Clay,
                    receive: Good::Wood,
                }],
            )
            .is_err());
        assert_eq!(game.public.players[0].supply.clay, 0);
        assert_eq!(game.public.players[0].supply.wood, 1);
    }

    fn e082_c138_three_player_game() -> crate::model::Game {
        let mut definitions: Vec<_> = verified_band_e_cards()
            .into_iter()
            .filter(|c| c.id == "E082")
            .collect();
        for id in ["C138", "E053"] {
            if let Some(definition) = crate::cards::all_per_card_definitions()
                .into_iter()
                .find(|c| c.id == id)
            {
                definitions.push(definition);
            }
        }
        let mut hands = vec![vec!["E082".to_owned()], Vec::new(), Vec::new()];
        let mut minor_seats = [1usize, 0, 0];
        for i in 0..20 {
            let seat = if minor_seats[0] < 7 {
                0
            } else if minor_seats[1] < 7 {
                1
            } else {
                2
            };
            minor_seats[seat] += 1;
            let id = format!("M_E082_3P_{i}");
            definitions.push(CardDefinition {
                use_limit: None,
                id: id.clone(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
            hands[seat].push(id);
        }
        let mut occupation_seats = [0usize, 0, 0];
        for i in 0..21 {
            let seat = if occupation_seats[0] < 7 {
                0
            } else if occupation_seats[1] < 7 {
                1
            } else {
                2
            };
            occupation_seats[seat] += 1;
            let id = format!("O_E082_3P_{i}");
            definitions.push(CardDefinition {
                use_limit: None,
                id: id.clone(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
            hands[seat].push(id);
        }
        crate::model::Game::with_cards_and_hands_with_start_player(
            crate::model::Config {
                players: 3,
                seed: 7,
                ..crate::model::Config::default()
            },
            CardSet { definitions },
            hands,
            0,
        )
        .unwrap()
    }

    /// E082 and C138 both trigger after Day Laborer: the C138 choice pauses
    /// first, then the E082 exchange is offered once on resume without
    /// duplicating the earlier choice.
    #[test]
    fn e082_exchange_is_offered_after_a_prior_after_worker_choice() {
        use crate::engine::{Action, Detail};
        use crate::pending::{PendingResolution, Transition};
        let mut game = e082_c138_three_player_game();
        game.public.players[0].played_cards.push("E082".into());
        game.public.players[0].played_cards.push("C138".into());
        game.public.players[0].played_cards.push("E053".into());
        crate::card_special_ops::register_played_card_special_ops(
            &mut game.public.players[0],
            "E082",
        );
        game.public.players[0].supply.wood = 1;
        game.public.players[0].supply.food = 1;
        game.public.players[0].farm[2].stable = true;
        let food_before = game.public.players[0].supply.food;
        let Transition::Paused(first) = game
            .apply_with_decisions(Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            })
            .unwrap()
        else {
            panic!("C138 must pause first");
        };
        assert!(first.is_c138_day_laborer_offer());
        let Transition::Paused(second) = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"choice": "buy_boar"}),
            })
            .unwrap()
        else {
            panic!("E082 must be offered after C138 resolves");
        };
        assert!(second.is_e082_exchange_offer());
        let Transition::Paused(third) = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"give": "wood", "receive": "clay"}),
            })
            .unwrap()
        else {
            panic!("E053 must be offered after E082 resolves");
        };
        assert!(matches!(
            &third.kind,
            crate::pending::PendingKind::Custom { source_card, .. } if source_card == "E053"
        ));
        let Transition::Completed = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"count": 0}),
            })
            .unwrap()
        else {
            panic!("declining E053 must complete the Day Laborer action");
        };
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.food, food_before + 1);
        assert_eq!(owner.supply.wood, 0);
        assert_eq!(owner.supply.clay, 1);
        assert_eq!(owner.animal_count(crate::model::Animal::Boar), 1);
    }

    // E094 預言者 (Prophet): the definition matches the printed spec —
    // free occupation, 0 points, played area, prereq + mandatory normal-
    // cost renovation + optional normal-cost fence grant — and the card
    // stays out of the A/B two-player preset.
    #[test]
    fn e094_definition_matches_the_printed_spec_and_stays_out_of_the_preset() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E094").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        assert_eq!(card.effects.len(), 3, "prerequisite + renovation + fences");
        assert!(matches!(card.effects[1], CardEffect::OnPlayRenovate { .. }));
        assert!(matches!(card.effects[2], CardEffect::OnPlayBuildFences));
        let preset = verified_basic_card_set(2).unwrap();
        assert!(
            preset.definition("E094").is_none(),
            "E094 must stay out of the A/B two-player preset"
        );
    }

    // E159 老いた守銭奴 (Old Miser): definition matches the printed spec —
    // 4-player-only occupation, 0 cost, 0 points; each family member needs
    // 1 less food in the feeding phase (adults 2→1, newborns 1→0); family
    // members score 2 points each instead of 3 (data/bga-card-specs/E159.json).
    #[test]
    fn e159_definition_matches_printed_text_and_is_four_player_only() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E159").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        // The leading MinimumPlayers(4) prerequisite is what makes
        // `merge_card_variants` derive pool eligibility {4} (A155/B153
        // pattern), keeping E159 out of the 2/3-player pools while the
        // ledger eligibility columns stay `unknown`.
        let has_min_players = card.effects.iter().any(|e| {
            matches!(
                e,
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4)
                }
            )
        });
        assert!(has_min_players, "E159 must lead with MinimumPlayers(4)");
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::Passive {
                rule: PassiveRule::FeedingDiscountPerPerson(1)
            }
        )));
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::EndGameBonus {
                rule: ScoreBonusRule::FamilyWorthTwoInsteadOfThree
            }
        )));
        let preset = verified_basic_card_set(2).unwrap();
        assert!(
            preset.definition("E159").is_none(),
            "E159 must stay out of the A/B two-player preset"
        );
    }

    #[test]
    fn e159_pool_eligibility_is_four_players_only() {
        let registry = crate::registry::build_default_registry().unwrap();
        let id = registry.card_id("E159").unwrap();
        for players in 2..=4 {
            let pool = crate::registry::CardPool::new(&registry, players);
            assert_eq!(
                pool.eligible().contains(&id),
                players == 4,
                "E159 eligibility at {players} players"
            );
        }
    }

    #[test]
    fn e159_on_play_accumulates_the_feeding_discount() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E159".into());
        apply_on_play_effects(&set, &mut p, "E159").expect("E159 applies");
        assert_eq!(p.feeding_discount_per_person, 1);
    }

    #[test]
    fn e159_family_scores_two_points_each_at_end_game() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.family = 4;
        p.played_cards.push("E159".into());
        // Standard family category stays 3/person (12); the -family delta
        // lands in `card_bonus`, netting 2 points per family member. It is
        // never a negative-points category (C135 interplay).
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            -4
        );
        let sc = crate::score::score_with_cards(crate::score::ScoringInput::new(&p, 0), &set);
        assert_eq!(sc.categories["family"], 12);
        assert_eq!(sc.categories["card_bonus"], -4);
        // A cardless player keeps the standard 3 points per family member.
        let mut plain = Player::new(1, 0);
        plain.family = 4;
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&plain, 0)),
            0
        );
        assert_eq!(
            crate::score::score_with_cards(crate::score::ScoringInput::new(&plain, 0), &set)
                .categories["family"],
            12
        );
    }

    // --- E115 種の下僕 (Seed Servant) -------------------------------------
    // Spec: data/bga-card-specs/E115.json (occupation, no cost, 0 points;
    // after Grain Seeds -> optional Bake Bread, after Vegetable Seeds ->
    // optional Sow, every use; Grain Utilization never triggers).

    #[test]
    fn e115_definition_matches_printed_text_and_stays_out_of_preset() {
        let card = verified_band_e_cards()
            .into_iter()
            .find(|card| card.id == "E115")
            .expect("E115 is registered in the band-E catalog");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(card.effects.len(), 2);
        assert!(matches!(
            &card.effects[0],
            CardEffect::GrantActionAfterSpace {
                spaces,
                action,
                optional
            } if spaces == &vec![Space::GrainSeeds]
                && *action == crate::turn_flow_ops::GrantedActionKind::BakeBread
                && *optional
        ));
        assert!(matches!(
            &card.effects[1],
            CardEffect::GrantActionAfterSpace {
                spaces,
                action,
                optional
            } if spaces == &vec![Space::VegetableSeeds]
                && *action == crate::turn_flow_ops::GrantedActionKind::Sow
                && *optional
        ));

        // Band-E cards join the experimental pool only: reachable through
        // the full catalog, absent from the A/B two-player preset.
        let experimental = card_set_for_game(2, true);
        assert!(experimental.definition("E115").is_some());
        let preset = verified_basic_card_set(2).unwrap();
        assert!(preset.definition("E115").is_none());
    }

    /// A real 2-player game from the full catalog where seat 0 has played
    /// E115 at Lessons (free, no cost) and seat 1 is to move.
    fn e115_game_with_e115_played() -> Game {
        use crate::engine::{Action, Detail};

        let cards = card_set_for_game(2, true);
        assert!(cards.definition("E115").is_some());
        let mut other_occupations: Vec<String> = cards
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation && card.id != "E115")
            .map(|card| card.id.clone())
            .collect();
        other_occupations.sort();
        other_occupations.dedup();
        let minors: Vec<String> = cards
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement)
            .map(|card| card.id.clone())
            .collect();
        assert!(other_occupations.len() >= 13 && minors.len() >= 14);
        let mut seat0_hand = vec!["E115".to_string()];
        seat0_hand.extend(other_occupations.iter().take(6).cloned());
        seat0_hand.extend(minors.iter().take(7).cloned());
        let mut seat1_hand: Vec<String> =
            other_occupations.iter().skip(6).take(7).cloned().collect();
        seat1_hand.extend(minors.iter().skip(7).take(7).cloned());

        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            cards,
            vec![seat0_hand, seat1_hand],
            0,
        )
        .unwrap();
        assert_eq!(game.public.active_player, 0, "seat 0 must start");
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "E115".to_string(),
            },
        })
        .expect("E115 must be playable at Lessons");
        assert!(
            game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "E115"),
            "E115 entered the played area"
        );
        assert!(!game.has_pending(), "playing E115 raises no decision");
        assert_eq!(game.public.active_player, 1, "seat 1 moves next");
        game
    }

    #[test]
    fn e115_grain_seeds_grants_optional_bake_bread() {
        use crate::engine::{Action, Detail};
        use crate::model::Improvement;
        use crate::pending::{PendingKind, PendingResolution, Transition};
        use crate::turn_flow_ops::GrantedActionKind;

        let mut game = e115_game_with_e115_played();
        // Hand the Fireplace to seat 0 without duplicating the market copy,
        // so the paused game still passes state validation.
        game.public
            .improvement_market
            .retain(|improvement| *improvement != Improvement::Fireplace2);
        game.public.players[0]
            .improvements
            .push(Improvement::Fireplace2);
        game.public.players[0].supply.grain = 0;
        game.public.players[0].supply.food = 0;
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();

        let transition = game
            .apply_with_decisions(Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            })
            .unwrap();
        let pending = match transition {
            Transition::Paused(decision) => decision,
            Transition::Completed => panic!("E115 must pause with a granted Bake Bread"),
        };
        assert_eq!(pending.player, 0);
        assert_eq!(
            pending.kind,
            PendingKind::GrantedAction {
                source_card: "E115".to_string(),
                action: GrantedActionKind::BakeBread,
                trigger_space: Space::GrainSeeds,
                optional: true,
            }
        );
        // The Grain Seeds space itself paid out before the grant paused.
        assert_eq!(game.public.players[0].supply.grain, 1);

        // Declining the optional grant keeps the grain unspent.
        let mut declined = game.clone();
        assert_eq!(
            declined
                .resolve_pending_and_resume(PendingResolution::GrantedAction { detail: None })
                .unwrap(),
            Transition::Completed
        );
        assert_eq!(declined.public.players[0].supply.grain, 1);
        assert_eq!(declined.public.players[0].supply.food, 0);

        // Accepting the grant bakes 1 grain at the Fireplace (2 food)
        // through the canonical baker.
        let mut accepted = game.clone();
        assert_eq!(
            accepted
                .resolve_pending_and_resume(PendingResolution::GrantedAction {
                    detail: Some(Detail::Sow {
                        plantings: vec![],
                        bake: 1,
                    }),
                })
                .unwrap(),
            Transition::Completed
        );
        assert_eq!(accepted.public.players[0].supply.grain, 0);
        assert_eq!(accepted.public.players[0].supply.food, 2);
    }

    #[test]
    fn e115_granted_bake_after_real_harvest_triggers_a063_once() {
        use crate::engine::{Action, BakeAllocation, Detail};
        use crate::model::{Improvement, RoundCard};
        use crate::pending::{PendingKind, PendingResolution, Transition};

        let cards = card_set_for_game(4, true);
        let featured = ["A063", "E115"];
        let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![], vec![], vec![]];
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut pool = cards.definitions.iter().filter(|definition| {
                definition.kind == kind && !featured.contains(&definition.id.as_str())
            });
            for (seat, hand) in hands.iter_mut().enumerate() {
                hand.extend(
                    pool.by_ref()
                        .take(if seat == 0 { 6 } else { 7 })
                        .map(|definition| definition.id.clone()),
                );
            }
        }
        let mut game = (1..=64)
            .find_map(|seed| {
                let game = Game::with_cards_and_hands_with_start_player(
                    Config {
                        players: 4,
                        seed,
                        additional_action_space_enabled: false,
                    },
                    cards.clone(),
                    hands.clone(),
                    0,
                )
                .expect("legal four-player deal");
                (game.public.revealed.contains(&RoundCard::MajorImprovement)
                    || game
                        .hidden_round_deck
                        .iter()
                        .rev()
                        .take(3)
                        .any(|card| *card == RoundCard::MajorImprovement))
                .then_some(game)
            })
            .expect("Major Improvement is available by round 4");
        let safe = [
            Space::Forest,
            Space::Copse,
            Space::Grove,
            Space::Hollow,
            Space::ReedBank,
            Space::DayLaborer,
            Space::Fishing,
            Space::GrainSeeds,
        ];
        for round in 1..=4 {
            let owner_plays = match round {
                1 => [
                    (Space::Forest, Detail::None),
                    (
                        Space::Lessons,
                        Detail::PlayOccupation {
                            card_id: "E115".into(),
                        },
                    ),
                ],
                2 => [
                    (Space::ResourceMarket, Detail::None),
                    (Space::ClayPit, Detail::None),
                ],
                3 => [
                    (Space::ResourceMarket, Detail::None),
                    (
                        Space::MeetingPlace,
                        Detail::PlayMinor {
                            card_id: "A063".into(),
                        },
                    ),
                ],
                _ => [
                    (
                        Space::MajorImprovement,
                        Detail::Buy {
                            improvement: Improvement::Fireplace2,
                            instant_bake: 0,
                        },
                    ),
                    (Space::Fishing, Detail::None),
                ],
            };
            for (space, detail) in owner_plays.iter().cloned() {
                assert_eq!(game.public.active_player, 0);
                assert!(game.legal_spaces().contains(&space));
                game.apply(Action { space, detail })
                    .expect("legal owner work");
                for seat in 1..=3 {
                    assert_eq!(game.public.active_player, seat);
                    let space = safe
                        .iter()
                        .copied()
                        .find(|space| {
                            !owner_plays.iter().any(|(reserved, _)| reserved == space)
                                && game.legal_spaces().contains(space)
                        })
                        .expect("legal ordinary opponent space");
                    game.apply(Action {
                        space,
                        detail: Detail::None,
                    })
                    .unwrap();
                }
            }
        }
        assert_eq!(game.public.round, 5);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "A063"));
        let transition = game
            .apply_with_decisions(Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            })
            .unwrap();
        assert!(matches!(transition, Transition::Paused(p)
            if matches!(p.kind, PendingKind::GrantedAction {
                action: crate::turn_flow_ops::GrantedActionKind::BakeBread, ..
            }) && p.player == 0));
        let food = game.public.players[0].supply.food;
        let grain = game.public.players[0].supply.grain;
        for detail in [
            None,
            Some(Detail::Sow {
                plantings: vec![],
                bake: 1,
            }),
            Some(Detail::SowDetailed {
                plantings: vec![],
                baking: vec![BakeAllocation {
                    improvement: Improvement::Fireplace2,
                    grain: 1,
                }],
            }),
        ] {
            let accepted = detail.is_some();
            let mut branch = game.clone();
            assert_eq!(
                branch
                    .resolve_pending_and_resume(PendingResolution::GrantedAction { detail })
                    .unwrap(),
                Transition::Completed
            );
            let player = &branch.public.players[0];
            assert_eq!(player.supply.food, food + if accepted { 5 } else { 0 });
            assert_eq!(player.supply.grain, grain - u32::from(accepted));
            let replay = Game::replay_with_setup_and_start_player(
                branch.config.clone(),
                cards.clone(),
                Some(hands.clone()),
                Some(0),
                &branch.log.events,
            )
            .expect("legal work + granted action independently replay");
            assert_eq!(replay.public, branch.public);
        }
    }

    #[test]
    fn e115_vegetable_seeds_grants_optional_sow() {
        use crate::engine::{Action, Detail, Plant};
        use crate::model::RoundCard;
        use crate::pending::{PendingKind, PendingResolution, Transition};
        use crate::turn_flow_ops::GrantedActionKind;

        let mut game = e115_game_with_e115_played();
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        game.public.players[0].farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        if !game.public.revealed.contains(&RoundCard::VegetableSeeds) {
            game.public.revealed.push(RoundCard::VegetableSeeds);
        }

        let transition = game
            .apply_with_decisions(Action {
                space: Space::VegetableSeeds,
                detail: Detail::None,
            })
            .unwrap();
        let pending = match transition {
            Transition::Paused(decision) => decision,
            Transition::Completed => panic!("E115 must pause with a granted Sow"),
        };
        assert_eq!(pending.player, 0);
        assert_eq!(
            pending.kind,
            PendingKind::GrantedAction {
                source_card: "E115".to_string(),
                action: GrantedActionKind::Sow,
                trigger_space: Space::VegetableSeeds,
                optional: true,
            }
        );
        assert_eq!(game.public.players[0].supply.vegetable, 1);

        assert_eq!(
            game.resolve_pending_and_resume(PendingResolution::GrantedAction {
                detail: Some(Detail::Sow {
                    plantings: vec![Plant {
                        cell: 2,
                        crop: Crop::Vegetable,
                        extra: false,
                    }],
                    bake: 0,
                }),
            })
            .unwrap(),
            Transition::Completed
        );
        assert_eq!(
            game.public.players[0].farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 2,
            }
        );
        assert_eq!(game.public.players[0].supply.vegetable, 0);
    }

    #[test]
    fn e115_grain_utilization_does_not_trigger_and_headless_apply_declines() {
        use crate::engine::{Action, Detail};
        use crate::model::{Improvement, RoundCard};
        use crate::pending::Transition;

        let mut game = e115_game_with_e115_played();
        game.public
            .improvement_market
            .retain(|improvement| *improvement != Improvement::Fireplace2);
        game.public.players[0]
            .improvements
            .push(Improvement::Fireplace2);
        game.public.players[0].supply.food = 0;
        // Swap the round-1 card for Grain Utilization so revealed.len()
        // stays equal to round and the full deck set is preserved.
        if !game.public.revealed.is_empty() {
            let original = game.public.revealed[0];
            if let Some(pos) = game
                .hidden_round_deck
                .iter()
                .position(|card| *card == RoundCard::GrainUtilization)
            {
                game.hidden_round_deck[pos] = original;
                game.public.revealed[0] = RoundCard::GrainUtilization;
            }
        }
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        game.public.players[0].supply.grain = 1;

        // Grain Utilization is not Grain Seeds: E115 stays silent and the
        // space's own bake resolves without a pause.
        let transition = game
            .apply_with_decisions(Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![],
                    bake: 1,
                },
            })
            .unwrap();
        assert_eq!(
            transition,
            Transition::Completed,
            "E115 must not trigger on Grain Utilization"
        );
        assert_eq!(game.public.players[0].supply.grain, 0);
        assert_eq!(game.public.players[0].supply.food, 2);

        // Seat 1 takes the remaining round-1 worker; the one-shot path on
        // Grain Seeds then auto-declines the optional granted bake.
        assert_eq!(game.public.active_player, 1);
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .expect("one-shot apply must auto-decline the optional grant");
        assert!(!game.has_pending());
        assert_eq!(game.public.players[0].supply.grain, 1);
        assert_eq!(game.public.players[0].supply.food, 2);
    }

    // ------------------------------------------------------------------
    // E072 アーティチョーク畑 (Artichoke Field): card-as-field wiring.
    // Spec: data/bga-card-specs/E072.json; contract:
    // data/bga-card-tests/E072.json (E072-harvest-food, E072-no-harvest-no-
    // food, E072-many-goods-still-one-food, E072-other-card-field-no-food).
    // ------------------------------------------------------------------

    fn e072_definition() -> CardDefinition {
        verified_band_e_cards()
            .into_iter()
            .find(|card| card.id == "E072")
            .expect("E072 must be defined in verified_band_e_cards")
    }

    #[test]
    fn e072_definition_matches_printed_text_and_joins_the_pool() {
        let card = e072_definition();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 1);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(2)
            }
        )));
        // E072 enters the shared registry pool, so it is dealt like any other
        // band E minor improvement.
        assert!(card_set_for_game(2, true).definition("E072").is_some());
        let registry = build_default_registry().expect("default registry builds");
        assert!(registry.iter().any(|entry| entry.external_id == "E072"));
    }

    #[test]
    fn e072_play_registers_one_standard_card_field_exactly_once() {
        use crate::card_field::CardFieldCrop;
        use crate::card_zones::{play_from_hand_in_round, CardMoveCtx};
        use crate::model::{Config, Game};

        let mut game = Game::new(Config::default());
        game.replace_card_set(CardSet::new(vec![e072_definition()]));
        game.cards.hands[0] = vec!["E072".to_owned()];
        let mut improvement_market = Vec::new();

        {
            let mut ctx = CardMoveCtx {
                cards: &mut game.cards,
                players: &mut game.public.players,
                improvement_market: &mut improvement_market,
            };
            play_from_hand_in_round(&mut ctx, 0, "E072", 1).expect("E072 play resolves");
        }
        let owner = &game.public.players[0];
        assert_eq!(owner.played_cards, vec!["E072".to_owned()]);
        assert_eq!(owner.card_fields.len(), 1);
        let field = &owner.card_fields[0];
        assert_eq!(field.spec.card_id, "E072");
        assert_eq!(field.spec.counts_as_fields, 1);
        assert_eq!(field.spec.plants_as_fields, 1);
        assert!(field.spec.allowed_crops.contains(&CardFieldCrop::Grain));
        assert!(field.spec.allowed_crops.contains(&CardFieldCrop::Vegetable));
        assert!(!field.spec.is_farmyard_tile);
        assert_eq!(field.slots, vec![None]);

        // A duplicate registration fails closed (the deck holds one copy).
        assert!(crate::card_field::register_card_field(
            &mut game.public.players[0],
            crate::card_field::CardFieldSpec::standard("E072"),
        )
        .is_err());
    }

    /// Contract case `E072-harvest-food`: a sown E072 field yields its good and
    /// grants exactly 1 food in the same field phase.
    #[test]
    fn e072_harvest_food_when_this_card_field_yields() {
        use crate::card_field::{
            register_card_field, resow_card_field_free, CardFieldCrop, CardFieldSpec,
        };
        use crate::model::{Config, Game};

        let mut game = Game::new(Config::default());
        game.replace_card_set(CardSet::new(vec![e072_definition()]));
        game.public.round = 4;
        let p = &mut game.public.players[0];
        p.played_cards.push("E072".into());
        register_card_field(p, CardFieldSpec::standard("E072")).unwrap();
        resow_card_field_free(p, "E072", 0, CardFieldCrop::Vegetable).unwrap();
        // The contract stands exactly 1 vegetable on the card field; the
        // standard vegetable stack is 2, so trim it to the fixture shape.
        p.card_fields[0].slots[0].as_mut().unwrap().remaining = 1;
        let (food_before, vegetable_before) = (p.supply.food, p.supply.vegetable);

        game.harvest_fields().unwrap();

        let p = &game.public.players[0];
        // The vegetable was harvested from the card field into the supply...
        assert_eq!(p.supply.vegetable, vegetable_before + 1);
        // ...and the printed effect granted exactly 1 food.
        assert_eq!(p.supply.food, food_before + 1);
        // The slot emptied out, so the NEXT harvest must stay silent.
        assert_eq!(p.card_fields[0].slots, vec![None]);
    }

    /// Contract case `E072-no-harvest-no-food`: an empty card field grants
    /// nothing in the field phase.
    #[test]
    fn e072_no_harvest_no_food() {
        use crate::card_field::{register_card_field, CardFieldSpec};
        use crate::model::{Config, Game};

        let mut game = Game::new(Config::default());
        game.replace_card_set(CardSet::new(vec![e072_definition()]));
        game.public.round = 4;
        let p = &mut game.public.players[0];
        p.played_cards.push("E072".into());
        register_card_field(p, CardFieldSpec::standard("E072")).unwrap();
        let food_before = p.supply.food;

        game.harvest_fields().unwrap();

        assert_eq!(game.public.players[0].supply.food, food_before);
    }

    /// Contract case `E072-many-goods-still-one-food`: the food is 1 flat, not
    /// 1 per harvested good. The production spec plants as 1 field, so the
    /// fixture registers a two-slot E072 field to place two harvest events in
    /// one field phase — the grant stays at exactly 1 food.
    #[test]
    fn e072_food_is_flat_when_multiple_goods_harvest_in_one_field_phase() {
        use crate::card_field::{
            register_card_field, resow_card_field_free, CardFieldCrop, CardFieldSpec,
        };
        use crate::model::{Config, Game};

        let mut game = Game::new(Config::default());
        game.replace_card_set(CardSet::new(vec![e072_definition()]));
        game.public.round = 4;
        let p = &mut game.public.players[0];
        p.played_cards.push("E072".into());
        let mut two_slots = CardFieldSpec::standard("E072");
        two_slots.plants_as_fields = 2;
        register_card_field(p, two_slots).unwrap();
        resow_card_field_free(p, "E072", 0, CardFieldCrop::Grain).unwrap();
        resow_card_field_free(p, "E072", 1, CardFieldCrop::Vegetable).unwrap();
        let (food_before, grain_before, vegetable_before) =
            (p.supply.food, p.supply.grain, p.supply.vegetable);

        game.harvest_fields().unwrap();

        let p = &game.public.players[0];
        // Both slots yielded, but the food grant is still exactly 1.
        assert_eq!(p.supply.grain, grain_before + 1);
        assert_eq!(p.supply.vegetable, vegetable_before + 1);
        assert_eq!(p.supply.food, food_before + 1);
    }

    /// Contract case `E072-other-card-field-no-food`: harvesting from another
    /// card's field never triggers E072.
    #[test]
    fn e072_other_card_field_harvest_grants_no_food() {
        use crate::card_field::{
            register_card_field, resow_card_field_free, CardFieldCrop, CardFieldSpec,
        };
        use crate::model::{Config, Game};

        let mut game = Game::new(Config::default());
        game.replace_card_set(CardSet::new(vec![e072_definition()]));
        game.public.round = 4;
        let p = &mut game.public.players[0];
        p.played_cards.push("E072".into());
        register_card_field(p, CardFieldSpec::standard("E072")).unwrap();
        register_card_field(p, CardFieldSpec::standard("fixture-field")).unwrap();
        resow_card_field_free(p, "fixture-field", 0, CardFieldCrop::Vegetable).unwrap();
        let (food_before, vegetable_before) = (p.supply.food, p.supply.vegetable);

        game.harvest_fields().unwrap();

        let p = &game.public.players[0];
        // The other card field yielded its good, but E072 stayed silent.
        assert_eq!(p.supply.vegetable, vegetable_before + 1);
        assert_eq!(p.supply.food, food_before);
        assert!(p.card_fields[0].slots.iter().all(|slot| slot.is_none()));
    }

    /// The engine sow action reaches the E072 card field through the shared
    /// `card_field` rules: pay 1 seed, place the standard 3-grain stack, and
    /// reject duplicate or out-of-range card-field targets.
    #[test]
    fn e072_sow_reaches_the_card_field_through_the_engine() {
        use crate::card_field::{
            register_card_field, CardFieldCrop, CardFieldPlanting, CardFieldSpec,
        };
        use crate::engine::{card_field_sow_cell, sow, Plant};
        use crate::model::Player;

        let mut p = Player::new(0, 0);
        register_card_field(&mut p, CardFieldSpec::standard("E072")).unwrap();
        p.supply.grain = 2;

        sow(
            &mut p,
            &[Plant {
                cell: card_field_sow_cell(0, 0),
                crop: Crop::Grain,
                extra: false,
            }],
        )
        .expect("card-field sow resolves");
        assert_eq!(p.supply.grain, 1);
        assert_eq!(
            p.card_fields[0].slots[0],
            Some(CardFieldPlanting {
                crop: CardFieldCrop::Grain,
                remaining: 3,
            })
        );

        // The same slot cannot be sown twice, and an unknown card-field index
        // fails closed.
        assert!(sow(
            &mut p,
            &[Plant {
                cell: card_field_sow_cell(0, 0),
                crop: Crop::Grain,
                extra: false,
            }],
        )
        .is_err());
        assert!(sow(
            &mut p,
            &[Plant {
                cell: card_field_sow_cell(3, 0),
                crop: Crop::Grain,
                extra: false,
            }],
        )
        .is_err());
        assert_eq!(p.supply.grain, 1);
    }

    /// Full production loop: pay a seed through the engine sow, then let the
    /// harvest field phase yield the stack and grant the printed food.
    #[test]
    fn e072_sown_card_field_harvests_and_grants_food() {
        use crate::card_field::{register_card_field, CardFieldSpec};
        use crate::engine::{card_field_sow_cell, sow, Plant};
        use crate::model::{Config, Game};

        let mut game = Game::new(Config::default());
        game.replace_card_set(CardSet::new(vec![e072_definition()]));
        game.public.round = 4;
        let p = &mut game.public.players[0];
        p.played_cards.push("E072".into());
        register_card_field(p, CardFieldSpec::standard("E072")).unwrap();
        p.supply.grain = 1;
        sow(
            p,
            &[Plant {
                cell: card_field_sow_cell(0, 0),
                crop: Crop::Grain,
                extra: false,
            }],
        )
        .expect("card-field sow resolves");
        assert_eq!(p.supply.grain, 0);
        let food_before = p.supply.food;

        game.harvest_fields().unwrap();

        let p = &game.public.players[0];
        // 3 grains were placed; the field phase harvested exactly 1 back.
        assert_eq!(p.supply.grain, 1);
        assert_eq!(p.supply.food, food_before + 1);
        assert_eq!(
            p.card_fields[0].slots[0],
            Some(crate::card_field::CardFieldPlanting {
                crop: crate::card_field::CardFieldCrop::Grain,
                remaining: 2,
            })
        );
    }

    // E015 釘入れかご (Nail Basket) — Issue #2263. The contract cases
    // `data/bga-card-tests/E015.json` (`E015-normal` / `E015-declined`)
    // are mirrored through the real dispatcher: the offer opens only for
    // the owner's own wood-space use while the printed cost is payable,
    // and the accepted body pays 1 stone onto the used space plus the
    // granted Build Fences action, all through `Game::apply`-level play.
    use crate::engine::{Action, Detail};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    /// A 2-player full-catalog game where seat 0 has paid for and played
    /// E015 at the Meeting Place, and it is seat 0's turn again (the
    /// E115-fixture pattern).
    fn e015_game() -> Game {
        let cards = card_set_for_game(2, true);
        assert!(cards.definition("E015").is_some());
        let mut occupations: Vec<String> = cards
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation)
            .map(|card| card.id.clone())
            .collect();
        occupations.sort();
        occupations.dedup();
        let mut minors: Vec<String> = cards
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "E015")
            .map(|card| card.id.clone())
            .collect();
        minors.sort();
        minors.dedup();
        // `from_hands` (the M11 draft-to-game bridge) requires every seat to
        // hold exactly seven occupations and seven minor improvements; E015
        // itself is one of seat 0's seven minors, not an occupation.
        assert!(occupations.len() >= 14 && minors.len() >= 13);
        let mut seat0_hand = vec!["E015".to_string()];
        seat0_hand.extend(occupations.iter().take(7).cloned());
        seat0_hand.extend(minors.iter().take(6).cloned());
        let mut seat1_hand: Vec<String> = occupations.iter().skip(7).take(7).cloned().collect();
        seat1_hand.extend(minors.iter().skip(6).take(7).cloned());
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 2263,
                additional_action_space_enabled: false,
            },
            cards,
            vec![seat0_hand, seat1_hand],
            0,
        )
        .unwrap();
        assert_eq!(game.public.active_player, 0, "seat 0 must start");
        // E015 costs 1 reed (data/bga-card-specs/E015.json).
        game.public.players[0].supply.reed = 1;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E015".to_string(),
            },
        })
        .expect("E015 must be playable at the Meeting Place");
        assert!(
            game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "E015"),
            "E015 entered the played area"
        );
        assert!(!game.has_pending(), "playing E015 raises no decision");
        assert_eq!(game.public.active_player, 1, "seat 1 moves next");
        // Seat 1 takes an inert action so seat 0 becomes the actor again.
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.active_player, 0, "seat 0 acts again");
        game
    }

    /// Definition shape + pool placement (experimental only, eligibility
    /// stays unknown so the review gate keeps E015 out of official pools).
    #[test]
    fn e015_definition_is_minor_with_nail_basket_effect_in_experimental_pool() {
        let card = verified_band_e_cards()
            .into_iter()
            .find(|card| card.id == "E015")
            .expect("E015 is registered in the band-E catalog");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Reed, 1)]);
        assert_eq!(card.points, 1);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert!(matches!(
            card.effects.as_slice(),
            [CardEffect::AfterWorkerSpacePlaceStoneBuildFences { spaces }]
                if spaces == &vec![Space::Forest, Space::Copse, Space::Grove]
        ));

        // Band-E cards join the experimental pool only: reachable through
        // the full catalog, absent from the A/B two-player preset.
        let experimental = card_set_for_game(2, true);
        assert!(experimental.definition("E015").is_some());
        let preset = verified_basic_card_set(2).unwrap();
        assert!(preset.definition("E015").is_none());
    }

    /// Contract `E015-normal` (data/bga-card-tests/E015.json): the owner's
    /// own Forest use opens the accept/decline decision; accepting pays
    /// exactly 1 stone onto that space (`stone_delta -1`,
    /// `space_stone_after 1`) and takes the granted Build Fences action
    /// (`fences_action_taken true`).
    #[test]
    fn e015_normal_play_pays_stone_onto_space_and_builds_fences() {
        let mut game = e015_game();
        game.public.players[0].supply.stone = 2;
        game.public.players[0].supply.wood = 4;
        let stone_before = game.public.players[0].supply.stone;
        let wood_before = game.public.players[0].supply.wood;

        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        let pending = match transition {
            Transition::Paused(decision) => decision,
            Transition::Completed => panic!("E015 must pause with the nail-basket offer"),
        };
        assert_eq!(pending.player, 0);
        assert_eq!(
            pending.kind,
            PendingKind::AfterWorkerPlaceStoneBuildFences {
                source_card: "E015".to_string(),
                trigger_space: Space::Forest,
            }
        );
        // The Forest wood is collected before the offer; the stone stays in
        // supply until the owner accepts (the printed cost is paid on
        // acceptance, not on the offer).
        let wood_after_collect = game.public.players[0].supply.wood;
        assert!(
            wood_after_collect >= wood_before,
            "the space use collects its wood before the decision opens"
        );
        assert_eq!(game.public.players[0].supply.stone, stone_before);

        let done = game
            .resolve_pending_and_resume(PendingResolution::AfterWorkerPlaceStoneBuildFences {
                detail: Some(Detail::Fence {
                    pastures: vec![vec![4]],
                }),
            })
            .unwrap();
        assert_eq!(done, Transition::Completed);

        let owner = &game.public.players[0];
        assert_eq!(
            owner.supply.stone,
            stone_before - 1,
            "exactly 1 stone is paid"
        );
        assert_eq!(
            owner.supply.wood,
            wood_after_collect - 4,
            "the granted Build Fences action pays its 4 wood"
        );
        assert!(
            matches!(owner.farm[4].tile, Tile::Pasture { .. }),
            "the granted Build Fences action built cell 4"
        );
        assert_eq!(
            game.public.space_extra_goods[&Space::Forest],
            std::collections::BTreeMap::from([(Good::Stone, 1)]),
            "the paid stone waits on the used space for the next visitor"
        );
        assert!(!game.has_pending(), "the action completed after resolution");
    }

    /// Contract `E015-declined`: declining the printed "may" changes
    /// nothing — no stone leaves the supply, no space is fenced, no stone
    /// waits on the space.
    #[test]
    fn e015_declined_changes_nothing() {
        let mut game = e015_game();
        game.public.players[0].supply.stone = 1;
        game.public.players[0].supply.wood = 4;

        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        let pending = match transition {
            Transition::Paused(decision) => decision,
            Transition::Completed => panic!("E015 must pause with the nail-basket offer"),
        };
        assert_eq!(pending.player, 0, "the offer goes to the E015 owner");
        let stone_at_pause = game.public.players[0].supply.stone;
        let wood_at_pause = game.public.players[0].supply.wood;

        let done = game
            .resolve_pending_and_resume(PendingResolution::AfterWorkerPlaceStoneBuildFences {
                detail: None,
            })
            .unwrap();
        assert_eq!(done, Transition::Completed);
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.stone, stone_at_pause, "no stone was paid");
        assert_eq!(owner.supply.wood, wood_at_pause, "no fence was paid for");
        assert!(
            matches!(owner.farm[4].tile, Tile::Empty),
            "no pasture was built"
        );
        assert!(
            !game.public.space_extra_goods.contains_key(&Space::Forest),
            "no stone waits on the space"
        );
    }

    /// The offer is gated: without the printed 1-stone cost there is no
    /// decision at all (the interactive dispatch completes untouched).
    #[test]
    fn e015_not_offered_without_stone() {
        let mut game = e015_game();
        game.public.players[0].supply.stone = 0;
        game.public.players[0].supply.wood = 4;

        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        assert!(
            matches!(transition, Transition::Completed),
            "an unpayable printed cost must not open a decision"
        );
        assert!(!game.has_pending());
        assert!(game.public.space_extra_goods.is_empty());
        assert!(matches!(game.public.players[0].farm[4].tile, Tile::Empty));
    }

    /// One-shot headless `apply` never stalls on the optional decision and
    /// never pays without a choice (E115/B016 precedent): the effect
    /// resolves without opening a pending at all.
    #[test]
    fn e015_headless_apply_never_stalls_or_spends() {
        let mut game = e015_game();
        game.public.players[0].supply.stone = 1;
        game.public.players[0].supply.wood = 4;

        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("headless play must never stall on E015");
        assert!(!game.has_pending());
        assert_eq!(
            game.public.players[0].supply.stone, 1,
            "headless play never spends the stone without a decision"
        );
        assert!(game.public.space_extra_goods.is_empty());
        assert!(matches!(game.public.players[0].farm[4].tile, Tile::Empty));
    }

    /// Another seat's wood-space use never opens the owner's nail basket:
    /// the after-worker scan only offers the effect for the actor's own
    /// use (`ctx.actor == ctx.card_owner`).
    #[test]
    fn e015_other_seats_wood_use_does_not_trigger() {
        let mut game = e015_game();
        game.public.players[0].supply.stone = 1;
        game.public.players[0].supply.wood = 4;
        // Seat 0 moves aside so seat 1 becomes the actor. DayLaborer was
        // already taken by seat 1 inside the fixture, so seat 0 uses the
        // other inert round-1 space (Grain Seeds) instead.
        game.apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.active_player, 1);

        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        assert!(
            matches!(transition, Transition::Completed),
            "another seat's Forest use must not open E015's decision"
        );
        assert!(!game.has_pending());
        assert_eq!(
            game.public.players[0].supply.stone, 1,
            "the owner's stone is untouched"
        );
        assert!(game.public.space_extra_goods.is_empty());
        assert!(matches!(game.public.players[0].farm[4].tile, Tile::Empty));
    }

    /// A save taken mid-pause keeps the decision and its state hash, and
    /// the reloaded game accepts the Build Fences detail cleanly.
    #[test]
    fn e015_paused_decision_survives_save_load() {
        let mut game = e015_game();
        game.public.players[0].supply.stone = 1;
        game.public.players[0].supply.wood = 4;

        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        assert!(matches!(transition, Transition::Paused(_)));

        let saved = serde_json::to_string(&game).unwrap();
        let mut reloaded: Game = serde_json::from_str(&saved).unwrap();
        assert_eq!(reloaded.state_hash(), game.state_hash());

        let done = reloaded
            .resolve_pending_and_resume(PendingResolution::AfterWorkerPlaceStoneBuildFences {
                detail: Some(Detail::Fence {
                    pastures: vec![vec![4]],
                }),
            })
            .unwrap();
        assert_eq!(done, Transition::Completed);
        assert_eq!(reloaded.public.players[0].supply.stone, 0);
        assert!(matches!(
            reloaded.public.players[0].farm[4].tile,
            Tile::Pasture { .. }
        ));
    }
}

#[cfg(test)]
mod e166_roastmaster_tests {
    use crate::cards::card_set_for_game;
    use crate::model::{Animal, Config, Game, Good, Space};

    fn e166_game() -> Game {
        // A genuine four-player deal: the real registered E166 plus effect-less
        // fillers dealt through explicit hands, and E166 played through the
        // ordinary Lessons action. Injecting E166 into `played_cards` while it
        // is still in the hand would duplicate one card across two locations
        // and make every save/reload round trip fail the card partition
        // validation in `load_json`.
        use crate::cards::{CardDefinition, CardKind, CardSet, PostPlayDestination};
        let actual = card_set_for_game(4, true)
            .definition("E166")
            .expect("E166 is in the four-player set")
            .clone();
        let mut definitions = vec![actual];
        let mut hands = vec![vec!["E166".to_owned()], Vec::new(), Vec::new(), Vec::new()];
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            for (seat, hand) in hands.iter_mut().enumerate() {
                let need = if kind == CardKind::Occupation && seat == 0 {
                    6 // E166 already occupies one seat-0 occupation slot
                } else {
                    7
                };
                for index in 0..need {
                    let id = format!("E166_FIXTURE_{kind:?}_{seat}_{index}");
                    definitions.push(CardDefinition {
                        id: id.clone(),
                        kind,
                        cost: vec![],
                        points: 0,
                        effects: vec![],
                        use_limit: None,
                        post_play: PostPlayDestination::PlayedArea,
                    });
                    hand.push(id);
                }
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 4,
                seed: 0xE166,
                additional_action_space_enabled: false,
            },
            CardSet { definitions },
            hands,
            0,
        )
        .expect("valid E166 game");
        game.apply(crate::engine::Action {
            space: Space::Lessons,
            detail: crate::engine::Detail::PlayOccupation {
                card_id: "E166".into(),
            },
        })
        .expect("seat 0 plays E166 at Lessons");
        // The Lessons play consumed seat 0's first worker and passed the turn
        // on; park seats 1-3 on harmless accumulation spaces so the seat-0
        // turn returns and the tests' Fishing/Traveling Players placements
        // belong to the E166 owner.
        for space in [Space::ClayPit, Space::ReedBank, Space::Copse] {
            game.apply(crate::engine::Action {
                space,
                detail: crate::engine::Detail::None,
            })
            .unwrap_or_else(|error| panic!("rival placement on {space:?}: {error}"));
        }
        assert_eq!(game.public.active_player, 0, "the seat-0 turn returns");
        game
    }

    fn take_worker_action(game: &mut Game, space: Space) {
        game.apply_with_plans(
            crate::engine::Action {
                space,
                detail: crate::engine::Detail::None,
            },
            None,
            None,
            &crate::harvest::SimpleHarvestDetails,
        )
        .unwrap_or_else(|error| panic!("worker action on {space:?} failed: {error}"));
    }

    fn cattle_pet_plan() -> serde_json::Value {
        serde_json::to_value(crate::engine::AnimalPlan {
            animal: Animal::Cattle,
            to_pastures: vec![],
            to_stables: vec![],
            pet: true,
            cook: 0,
            discard: 0,
            to_cards: vec![],
        })
        .expect("AnimalPlan serializes")
    }

    #[test]
    fn e166_is_in_the_normal_four_player_experimental_card_pool() {
        assert!(card_set_for_game(2, true).definition("E166").is_none());
        assert!(card_set_for_game(3, true).definition("E166").is_none());
        assert!(card_set_for_game(4, true).definition("E166").is_some());
        let definition = crate::cards::verified_band_e_cards()
            .into_iter()
            .find(|card| card.id == "E166")
            .expect("E166 has a standard card definition");
        assert_eq!(definition.kind, crate::cards::CardKind::Occupation);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        assert_eq!(
            definition.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        assert_eq!(definition.effects.len(), 3);
        assert!(definition.effects.iter().any(|effect| matches!(
            effect,
            crate::cards::CardEffect::Prerequisite {
                rule: crate::cards::CardRequirement::MinimumPlayers(4)
            }
        )));
    }

    #[test]
    fn e166_normal_fishing_action_offers_owner_choice_and_applies_food_transfer() {
        let mut game = e166_game();
        game.public.accumulations.insert(Space::Fishing, 2);
        game.public.accumulations.insert(Space::TravelingPlayers, 3);
        let food_before = game.public.players[0].supply.get(Good::Food);
        let cattle_before = game.public.players[0].animal_count(Animal::Cattle);

        take_worker_action(&mut game, Space::Fishing);

        let pending = game
            .pending
            .as_ref()
            .expect("E166 offers its optional exchange");
        assert_eq!(pending.player, 0);
        assert_eq!(
            pending
                .context
                .get("type")
                .and_then(serde_json::Value::as_str),
            Some("e166_roastmaster")
        );
        assert_eq!(
            game.public.accumulations.get(&Space::TravelingPlayers),
            Some(&3),
            "the destination does not change before the answer"
        );
        let food_at_offer = game.public.players[0].supply.get(Good::Food);

        game.resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": true, "plan": cattle_pet_plan()}),
        })
        .expect("accepting E166 resolves the worker action");

        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_at_offer - 1,
            "one of the normally collected food is transferred"
        );
        assert_eq!(
            game.public.accumulations.get(&Space::TravelingPlayers),
            Some(&4),
            "the transferred food lands on the paired accumulation"
        );
        assert_eq!(
            game.public.players[0].animal_count(Animal::Cattle),
            cattle_before + 1
        );
        assert!(food_at_offer > food_before);
        assert!(game.pending.is_none());
    }

    #[test]
    fn e166_decline_keeps_all_food_and_does_not_change_the_other_accumulation() {
        let mut game = e166_game();
        game.public.accumulations.insert(Space::TravelingPlayers, 2);
        game.public.accumulations.insert(Space::Fishing, 5);

        take_worker_action(&mut game, Space::TravelingPlayers);

        let food_at_offer = game.public.players[0].supply.get(Good::Food);
        let cattle_before = game.public.players[0].animal_count(Animal::Cattle);
        assert!(
            game.pending.is_some(),
            "Traveling Players uses the same E166 path"
        );
        game.resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": false}),
        })
        .expect("declining E166 resolves the worker action");

        assert_eq!(game.public.players[0].supply.get(Good::Food), food_at_offer);
        assert_eq!(game.public.accumulations.get(&Space::Fishing), Some(&5));
        assert_eq!(
            game.public.players[0].animal_count(Animal::Cattle),
            cattle_before
        );
        assert!(game.pending.is_none());
    }

    #[test]
    fn e166_does_not_offer_when_the_used_space_was_empty_before_collection() {
        let mut game = e166_game();
        game.public.accumulations.remove(&Space::Fishing);
        game.public.accumulations.insert(Space::TravelingPlayers, 1);

        take_worker_action(&mut game, Space::Fishing);

        assert!(game.pending.is_none());
        assert_eq!(
            game.public.accumulations.get(&Space::TravelingPlayers),
            Some(&1)
        );
    }

    #[test]
    fn e166_traveling_players_accept_moves_food_to_the_fishing_accumulation() {
        let mut game = e166_game();
        game.public.accumulations.insert(Space::TravelingPlayers, 3);
        game.public.accumulations.insert(Space::Fishing, 1);
        let food_before = game.public.players[0].supply.get(Good::Food);
        let cattle_before = game.public.players[0].animal_count(Animal::Cattle);

        take_worker_action(&mut game, Space::TravelingPlayers);

        let pending = game
            .pending
            .as_ref()
            .expect("E166 offers its optional exchange on Traveling Players");
        assert_eq!(pending.player, 0);
        assert_eq!(
            game.public.accumulations.get(&Space::Fishing),
            Some(&1),
            "the destination does not change before the answer"
        );
        let food_at_offer = game.public.players[0].supply.get(Good::Food);
        assert_eq!(food_at_offer, food_before + 3);

        game.resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": true, "plan": cattle_pet_plan()}),
        })
        .expect("accepting E166 on Traveling Players resolves the worker action");

        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_before + 2,
            "one of the collected food is paid for the cattle"
        );
        assert_eq!(
            game.public.accumulations.get(&Space::Fishing),
            Some(&2),
            "the transferred food lands on the Fishing accumulation"
        );
        assert_eq!(
            game.public.players[0].animal_count(Animal::Cattle),
            cattle_before + 1
        );
        assert!(game.pending.is_none());
    }

    #[test]
    fn e166_failed_cattle_placement_leaves_every_ledger_untouched() {
        let mut game = e166_game();
        game.public.accumulations.insert(Space::Fishing, 2);
        take_worker_action(&mut game, Space::Fishing);
        let pending = game
            .pending
            .as_ref()
            .expect("E166 offers its optional exchange");
        assert_eq!(pending.player, 0);
        let food_at_offer = game.public.players[0].supply.get(Good::Food);
        let cattle_before = game.public.players[0].animal_count(Animal::Cattle);
        let paired_before = game
            .public
            .accumulations
            .get(&Space::TravelingPlayers)
            .copied()
            .unwrap_or(0);

        // A placement plan naming a pasture the owner does not have must fail
        // the whole exchange: no food payment, no accumulation move, no cattle.
        let invalid_plan = serde_json::json!({
            "animal": "cattle",
            "to_pastures": [[9999, 1]],
            "to_stables": [],
            "pet": false,
            "cook": 0,
            "discard": 0,
            "to_cards": [],
        });
        assert!(game
            .resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
                payload: serde_json::json!({"confirmed": true, "plan": invalid_plan}),
            })
            .is_err());

        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_at_offer,
            "the food payment is rolled back with the failed placement"
        );
        assert_eq!(
            game.public.players[0].animal_count(Animal::Cattle),
            cattle_before
        );
        assert_eq!(
            game.public
                .accumulations
                .get(&Space::TravelingPlayers)
                .copied()
                .unwrap_or(0),
            paired_before,
            "the paired accumulation keeps its natural value"
        );
        assert!(game.pending.is_some(), "the decision stays resolvable");

        game.resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": false}),
        })
        .expect("declining after the failed resume resolves the worker action");
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_at_offer,
            "a decline changes nothing"
        );
    }

    #[test]
    fn e166_pending_survives_save_reload_and_matches_a_direct_replay() {
        let mut game = e166_game();
        game.public.accumulations.insert(Space::Fishing, 2);
        game.public.accumulations.insert(Space::TravelingPlayers, 1);
        take_worker_action(&mut game, Space::Fishing);
        assert!(
            game.pending.is_some(),
            "E166 pauses on the optional exchange"
        );

        // The direct accumulation edits above are baked into the recorded
        // events' prestate hashes, so `Game::load_json`'s organic replay from
        // the deal-time initial state cannot reconstruct them (the E130/E023/
        // D150/B025 hand-rigged fixture precedent). Assert the canonical save
        // path instead: the save/deserialize round trip preserves both hashes
        // and the open E166 decision, and the reloaded decision resolves to
        // exactly the accepted exchange. The organic replay of a genuinely
        // web-driven game is covered by `assert_session_replay` in the web
        // tests and by the browser E2E save/reload.
        let saved = game.save_json().expect("E166 game saves");
        let mut reloaded: Game = serde_json::from_str(&saved).expect("deserialize the save");
        assert_eq!(
            reloaded.state_hash(),
            game.state_hash(),
            "save/reload preserves the state hash"
        );
        assert_eq!(
            reloaded.integrity_hash(),
            game.integrity_hash(),
            "save/reload preserves the integrity stamp"
        );
        let pending = reloaded
            .pending
            .as_ref()
            .expect("the E166 decision survives the save/reload round trip");
        assert_eq!(pending.player, 0);
        assert_eq!(
            pending
                .context
                .get("type")
                .and_then(serde_json::Value::as_str),
            Some("e166_roastmaster")
        );
        let answer = crate::pending::PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": true, "plan": cattle_pet_plan()}),
        };
        game.resolve_pending_and_resume(answer.clone())
            .expect("direct resolve");
        reloaded
            .resolve_pending_and_resume(answer)
            .expect("resolve after reload");

        assert_eq!(
            game.state_hash(),
            reloaded.state_hash(),
            "save/reload reproduces the accepted exchange exactly"
        );
        assert_eq!(
            game.public.accumulations.get(&Space::TravelingPlayers),
            Some(&2),
            "the transferred food lands on the paired accumulation"
        );
        assert_eq!(
            game.public.accumulations.get(&Space::Fishing),
            None,
            "the used space stays empty after its collection"
        );
    }
}
