//! Unit tests extracted from `src/policy.rs`.

#[cfg(test)]
mod card_choice_tests {
    use super::super::*;
    use crate::cards::{CardDefinition, CardEffect, CardKind};

    #[test]
    fn e122_cpu_records_its_own_gain_without_removing_the_human_choice() {
        use crate::model::Config;
        use crate::pending::{PendingKind, PendingResolution, Transition};

        let set = crate::cards::card_set_for_game(2, true);
        let mut hands = vec![Vec::new(); 2];
        for (kind, chosen) in [
            (CardKind::Occupation, "E122"),
            (CardKind::MinorImprovement, "A016"),
        ] {
            let mut ids: Vec<_> = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind)
                .map(|card| card.id.clone())
                .collect();
            let first = ids.iter().position(|id| id == chosen).unwrap();
            ids.swap(0, first);
            for (seat, hand) in hands.iter_mut().enumerate() {
                hand.extend_from_slice(&ids[seat * 7..(seat + 1) * 7]);
            }
        }
        let mut original = (0..100)
            .find_map(|seed| {
                let g = Game::with_cards_and_hands_with_start_player(
                    Config {
                        players: 2,
                        seed,
                        ..Config::default()
                    },
                    set.clone(),
                    hands.clone(),
                    0,
                )
                .unwrap();
                g.public
                    .revealed
                    .contains(&crate::model::RoundCard::MajorImprovement)
                    .then_some(g)
            })
            .expect("seed revealing Major Improvement in R1");
        original
            .apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "E122".into(),
                },
            })
            .unwrap();
        original
            .apply(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .unwrap();
        let action = Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "A016".into(),
            },
        };
        let saved = original.save_json().unwrap();
        assert!(original.apply(action.clone()).is_err());
        assert_eq!(original.save_json().unwrap(), saved);

        let mut human = original.clone();
        let Transition::Paused(offer) = human.apply_with_decisions(action.clone()).unwrap() else {
            panic!("interactive E122 must pause")
        };
        let PendingKind::ChooseGain {
            source_card,
            options,
        } = &offer.kind
        else {
            panic!("expected the printed gain choice")
        };
        assert_eq!(source_card, "E122");
        assert_eq!(options.len(), 2);
        let wood = options
            .iter()
            .find(|option| option.good == Good::Wood)
            .unwrap()
            .clone();
        let clay = options
            .iter()
            .find(|option| option.good == Good::Clay)
            .unwrap()
            .clone();
        let mut manual_clay = human.clone();
        manual_clay
            .resolve_pending_and_resume(PendingResolution::ChooseGain { chosen: clay })
            .unwrap();
        assert_eq!(manual_clay.public.players[0].supply.clay, 2);

        human
            .resolve_pending_and_resume(PendingResolution::ChooseGain { chosen: wood })
            .unwrap();
        apply_policy_action(&mut original, action, &crate::harvest::SimpleHarvestDetails).unwrap();
        let ai = original.save_json().unwrap();
        assert_eq!(human.save_json().unwrap(), ai);
        assert_eq!(Game::load_json(&ai).unwrap().save_json().unwrap(), ai);

        // From the same legal setup, let the other player take the start
        // marker in R3. The fixture E122 owner then works last in R4.
        let mut last = Game::load_json(&saved).unwrap();
        for space in [
            Space::GrainSeeds,
            Space::DayLaborer,
            Space::DayLaborer,
            Space::Fishing,
            Space::ClayPit,
            Space::ReedBank,
            Space::DayLaborer,
            Space::MeetingPlace,
            Space::ClayPit,
            Space::Fishing,
            Space::Fishing,
            Space::DayLaborer,
            Space::ReedBank,
        ] {
            last.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        let action = Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "A016".into(),
            },
        };
        assert_eq!((last.public.round, last.public.active_player), (4, 0));
        assert!(last.will_harvest_after_work());
        let mut interactive = last.clone();
        let Transition::Paused(offer) = interactive.apply_with_decisions(action.clone()).unwrap()
        else {
            panic!("E122 still pauses on the final worker")
        };
        assert!(
            matches!(&offer.kind, PendingKind::ChooseGain { source_card, .. } if source_card == "E122")
        );
        let saved = last.save_json().unwrap();
        struct CustomHarvest;
        impl HarvestDetailPolicy for CustomHarvest {
            fn plan_feeding(&self, _: &Observation) -> crate::harvest::FeedingPlan {
                panic!("an unsupported continuation must not invoke the custom policy")
            }
        }
        assert!(apply_policy_action(&mut last, action.clone(), &CustomHarvest).is_err());
        assert_eq!(last.save_json().unwrap(), saved);

        let PendingKind::ChooseGain { options, .. } = &offer.kind else {
            unreachable!();
        };
        let supply = &interactive.public.players[0].supply;
        let chosen = options
            .iter()
            .min_by_key(|choice| (supply.get(choice.good), choice.good != Good::Wood))
            .unwrap()
            .clone();
        assert!(matches!(
            interactive
                .resolve_pending_and_resume(PendingResolution::ChooseGain { chosen })
                .unwrap(),
            Transition::Completed
        ));
        apply_policy_action(&mut last, action, &crate::harvest::SimpleHarvestDetails).unwrap();
        assert_eq!(last.public.round, 5);
        let cpu_save = last.save_json().unwrap();
        assert_eq!(interactive.save_json().unwrap(), cpu_save);
        assert_eq!(
            Game::load_json(&cpu_save).unwrap().save_json().unwrap(),
            cpu_save
        );
    }

    #[test]
    fn card_choice_uses_best_affordable_known_card_not_first() {
        let game = crate::model::Game::new(crate::model::Config::default());
        let mut obs = game.observation(game.public.active_player).unwrap();
        for (id, food) in [("weak", 1), ("strong", 3)] {
            obs.card_definitions.push(CardDefinition {
                use_limit: None,
                id: id.into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: food,
                }],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
            obs.hand.push(id.into());
        }
        let action = CardChoiceDetails.produce(&obs, Space::Lessons).unwrap();
        assert_eq!(
            action.detail,
            Detail::PlayOccupation {
                card_id: "strong".into()
            }
        );
        assert_eq!(
            SimpleDetails.produce(&obs, Space::Lessons).unwrap().detail,
            Detail::PlayOccupation {
                card_id: "weak".into()
            }
        );
    }

    #[test]
    fn card_choice_does_not_count_unmet_conditional_gains() {
        use crate::cards::{CardDefinition, CardEffect, CardKind};
        let game = crate::model::Game::new(crate::model::Config::default());
        let mut obs = game.observation(game.public.active_player).unwrap();
        obs.card_definitions = vec![
            CardDefinition {
                use_limit: None,
                id: "bait".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::OnPlayGainPerStored {
                    stored: Good::Wood,
                    divisor: 2,
                    good: Good::Food,
                    amount: 5,
                }],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "house_bait".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::OnPlayGainIfHouse {
                    house: House::Stone,
                    rooms: 2,
                    good: Good::Food,
                    amount: 5,
                }],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "sure_food".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 1,
                }],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            },
        ];
        obs.hand = vec!["bait".into(), "house_bait".into(), "sure_food".into()];
        let action = CardChoiceDetails.produce(&obs, Space::Lessons).unwrap();
        assert_eq!(
            action.detail,
            Detail::PlayOccupation {
                card_id: "sure_food".into()
            }
        );
    }

    /// A010 板張りの小屋 (Issue #2344): printed 大きい進歩-only play channel.
    /// The boardless `can_play_in_context` defers the channel check to the
    /// play dispatcher (documented on
    /// `CardRequirement::PlayViaMajorImprovementOnly`), so the card-aware
    /// policy must not offer the card through Meeting Place or a family
    /// growth follow-up, while the Major Improvement action stays open.
    #[test]
    fn card_choice_keeps_major_improvement_only_minors_off_the_minor_channels() {
        let set = crate::cards::card_set_for_game(2, true);
        assert!(
            set.definition("A010").is_some(),
            "A010 must be registered in the default pool for this fixture"
        );
        let game = Game::with_cards(Config::default(), set).unwrap();
        let mut obs = game.observation(game.public.active_player).unwrap();
        obs.hand = vec!["A010".into()];
        let seat = obs.player_id;
        obs.public.players[seat].supply.wood = 2;
        obs.public.players[seat].supply.reed = 1;
        for off_channel in [Space::MeetingPlace, Space::FamilyGrowthWithRoom] {
            let action = CardChoiceDetails
                .produce(&obs, off_channel)
                .unwrap_or_else(|| {
                    panic!("the policy must still produce a legal action for {off_channel:?}")
                });
            assert!(
                !matches!(
                    action.detail,
                    Detail::PlayMinor { .. } | Detail::GrowWithMinor { .. }
                ),
                "{off_channel:?} must not offer the major-improvement-only minor, got {:?}",
                action.detail
            );
        }
        let action = CardChoiceDetails
            .produce(&obs, Space::MajorImprovement)
            .expect("the Major Improvement action stays open for A010");
        assert_eq!(
            action.detail,
            Detail::PlayMinor {
                card_id: "A010".into()
            }
        );
    }

    #[test]
    fn no_hand_means_no_occupation_and_meeting_place_fallback() {
        let game = Game::new(Config::default());
        let obs = game.observation(game.public.active_player).unwrap();
        assert!(CardChoiceDetails.produce(&obs, Space::Lessons).is_none());
        assert_eq!(
            CardChoiceDetails
                .produce(&obs, Space::MeetingPlace)
                .unwrap()
                .detail,
            Detail::None
        );
    }

    #[test]
    fn round_space_detail_uses_the_same_discounted_cost_as_card_play() {
        use crate::cards::{
            CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets,
        };
        use crate::model::{RoundSpaceAction, RoundSpacePayload};
        let game = Game::new(Config::default());
        let mut obs = game.observation(game.public.active_player).unwrap();
        obs.public.players[obs.player_id].supply.wood = 0;
        obs.public.players[obs.player_id].improvement_wood_discount = 1;
        let mut card = CardDefinition {
            id: "discount-fixture".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
            effects: vec![],
        };
        obs.card_definitions.push(card.clone());
        assert!(matches!(
            card_play_detail(&obs, Space::MeetingPlace, card.id.clone(), false, 0),
            Some(Detail::PlayMinor { .. })
        ));
        card.effects.push(CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::ChooseOffsets {
                offsets: vec![3],
                min: 1,
                max: 1,
            },
            payloads: vec![RoundSpacePayload::Stable],
            action: Some(RoundSpaceAction::BuildStable),
            from_supply: true,
        });
        obs.card_definitions[0] = card.clone();
        assert!(
            matches!(card_play_detail(&obs, Space::MeetingPlace, card.id, false, 0), Some(Detail::PlayMinorWithRoundSpaces { rounds, .. }) if rounds == [4])
        );
    }

    #[test]
    fn simple_details_can_choose_existing_pasture_if_no_open_stable_site() {
        let game = Game::new(Config::default());
        let mut obs = game.observation(game.public.active_player).unwrap();
        let p = &mut obs.public.players[obs.player_id];
        p.supply.wood = 2;
        for cell in &mut p.farm {
            if matches!(cell.tile, Tile::Empty) {
                cell.tile = Tile::Field {
                    crop: None,
                    remaining: 0,
                };
            }
        }
        // This observation isolates policy target selection. The rule engine
        // validates real farm topology independently on action application.
        p.farm[14].tile = Tile::Pasture { id: 0 };
        let decision = SimpleDetails.produce(&obs, Space::FarmExpansion).unwrap();
        assert_eq!(
            decision.detail,
            Detail::Build {
                rooms: vec![],
                stables: vec![14],
            }
        );
    }

    #[test]
    fn simple_details_uses_c056_clay_for_an_affordable_stable() {
        let set = crate::cards::card_set_for_game(2, true);
        let mut game = Game::with_cards(Config::default(), set).unwrap();
        let seat = game.public.active_player;
        let player = &mut game.public.players[seat];
        player.played_cards.push("C056".into());
        player.supply.wood = 1;
        player.supply.clay = 1;
        assert!(game.legal_spaces().contains(&Space::FarmExpansion));
        let observation = game.observation(seat).unwrap();
        let decision = SimpleDetails
            .produce(&observation, Space::FarmExpansion)
            .expect("C056 makes a clay stable affordable");
        assert!(
            matches!(decision.detail, Detail::Build { ref rooms, ref stables }
            if rooms.is_empty() && stables.len() == 1)
        );
        game.apply(decision).unwrap();
        assert_eq!(game.public.players[seat].supply.clay, 0);
        assert_eq!(game.public.players[seat].supply.wood, 1);
    }

    #[test]
    fn decision_observer_does_not_change_the_game() {
        let mut plain = Game::new(Config {
            players: 4,
            seed: 71,
            additional_action_space_enabled: false,
        });
        let mut observed = plain.clone();
        play_to_end(&mut plain, &GreedyPolicy, &SimpleDetails).unwrap();
        let mut max_ns = 0u64;
        let mut decisions = 0usize;
        play_to_end_observed(
            &mut observed,
            &GreedyPolicy,
            &SimpleDetails,
            &SimpleHarvestDetails,
            |_, ns| {
                max_ns = max_ns.max(ns);
                decisions += 1;
            },
        )
        .unwrap();
        assert_eq!(plain.state_hash(), observed.state_hash());
        assert!(decisions > 0);
        assert!(max_ns > 0, "whole-decision timing must be recorded");
    }
}

#[cfg(test)]
mod cultivation_card_field_tests {
    use super::super::*;
    use crate::card_field::{CardFieldCrop, CardFieldSpec};

    /// A game whose active player has played E072 アーティチョーク畑 and whose
    /// farmyard blocks both halves of the physical Cultivation decision: one
    /// growing field at cell 0 (not an empty sow target) and empty cells only
    /// at 13/14 (3x5 grid), neither orthogonally adjacent to that field, so
    /// neither `empty_field_target` nor `available_field` finds a target.
    /// Cultivation stays legal only through E072's empty virtual slot.
    fn game_with_e072_and_blocked_farm(grain: u32, vegetable: u32) -> Game {
        let set = crate::cards::card_set_for_game(2, true);
        // 耕作 (Cultivation) is a stage-5 round card, first revealed for the
        // stage-5 rounds, so the fixture advances to that stage before shaping
        // the decision.
        let mut game = (0..300)
            .find_map(|seed| {
                let mut game = Game::with_cards(
                    Config {
                        players: 2,
                        seed,
                        additional_action_space_enabled: false,
                    },
                    set.clone(),
                )
                .unwrap();
                for hand in game.cards.hands.iter_mut() {
                    hand.retain(|id| id != "E072");
                }
                game.cards.undealt.retain(|id| id != "E072");
                while game.public.round < 12 {
                    game.start_round().expect("round start");
                }
                game.public
                    .revealed
                    .contains(&crate::model::RoundCard::Cultivation)
                    .then_some(game)
            })
            .expect("a seed whose stage-5 deck reveals Cultivation");
        let seat = game.public.active_player;
        let player = &mut game.public.players[seat];
        player.played_cards.push("E072".into());
        // The same registration the real play path performs
        // (card_zones::play_from_hand_in_round).
        crate::card_field::register_card_field(player, CardFieldSpec::standard("E072")).unwrap();
        player.farm[0].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        for cell in player.farm.iter_mut().skip(1) {
            cell.tile = Tile::Room;
        }
        player.farm[13].tile = Tile::Empty;
        player.farm[14].tile = Tile::Empty;
        player.supply.grain = grain;
        player.supply.vegetable = vegetable;
        game
    }

    /// Regression for the seed-778 paired-eval CI failure (PR #2936): a
    /// Cultivation decision that is legal only through a played card field
    /// must sow into that card field instead of emitting the empty
    /// `Detail::Cultivate` the engine rejects with "must cultivate".
    #[test]
    fn cultivation_sows_into_a_card_field_when_the_board_has_no_plow_or_sow_target() {
        let mut game = game_with_e072_and_blocked_farm(0, 1);
        let seat = game.public.active_player;
        assert!(
            game.legal_spaces().contains(&Space::Cultivation),
            "E072's empty slot keeps Cultivation legal"
        );
        let observation = game.observation(seat).unwrap();
        let action = SimpleDetails
            .produce(&observation, Space::Cultivation)
            .expect("a legal Cultivation decision must have a detail");
        game.apply(action).expect("the card-field sow must apply");
        let player = &game.public.players[seat];
        let slot = player.card_fields[0].slots[0];
        assert!(slot.is_some(), "the vegetable is sown into the E072 slot");
        assert_eq!(slot.unwrap().crop, CardFieldCrop::Vegetable);
        assert_eq!(player.supply.vegetable, 0, "one seed is paid");
    }

    /// Same supply precedence as physical plantings: grain before vegetable.
    #[test]
    fn cultivation_card_field_sow_prefers_grain_like_physical_fields() {
        let mut game = game_with_e072_and_blocked_farm(1, 1);
        let seat = game.public.active_player;
        let observation = game.observation(seat).unwrap();
        let action = SimpleDetails
            .produce(&observation, Space::Cultivation)
            .expect("a legal Cultivation decision must have a detail");
        game.apply(action).expect("the card-field sow must apply");
        let player = &game.public.players[seat];
        let slot = player.card_fields[0].slots[0].expect("the slot is sown");
        assert_eq!(slot.crop, CardFieldCrop::Grain);
        assert_eq!(player.supply.grain, 0);
        assert_eq!(player.supply.vegetable, 1);
    }
}
