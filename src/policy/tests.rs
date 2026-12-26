//! Unit tests extracted from `src/policy.rs`.

#[cfg(test)]
mod card_choice_tests {
    use super::super::*;
    use crate::cards::{CardDefinition, CardEffect, CardKind};

    fn e122_before_improvement(players: usize, minor: &str) -> Game {
        after_opening_occupation(
            players,
            minor,
            "E122",
            crate::cards::card_set_for_game(players, true),
        )
    }

    fn after_opening_occupation(
        players: usize,
        minor: &str,
        occupation: &str,
        set: crate::cards::CardSet,
    ) -> Game {
        use crate::model::Config;

        let mut hands = vec![Vec::new(); players];
        for (kind, chosen) in [
            (CardKind::Occupation, occupation),
            (CardKind::MinorImprovement, minor),
        ] {
            let mut ids: Vec<_> = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind)
                .map(|card| card.id.clone())
                .collect();
            let first = ids.iter().position(|id| id == chosen).unwrap();
            ids.swap(0, first);
            if players == 3 && kind == CardKind::Occupation {
                let salesman = ids.iter().position(|id| id == "E144").unwrap();
                ids.swap(7, salesman);
            }
            for (seat, hand) in hands.iter_mut().enumerate() {
                hand.extend_from_slice(&ids[seat * 7..(seat + 1) * 7]);
            }
        }
        let mut original = (0..100)
            .find_map(|seed| {
                let g = Game::with_cards_and_hands_with_start_player(
                    Config {
                        players,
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
                    card_id: occupation.into(),
                },
            })
            .unwrap();
        if players == 3 {
            original
                .apply(Action {
                    space: Space::ExtraLessons,
                    detail: Detail::PlayOccupation {
                        card_id: "E144".into(),
                    },
                })
                .unwrap();
        }
        original
            .apply(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .unwrap();
        original
    }

    #[test]
    fn c126_final_worker_preserves_custom_harvest_policy() {
        struct CustomHarvest;
        impl HarvestDetailPolicy for CustomHarvest {
            fn plan_feeding(&self, _: &Observation) -> crate::harvest::FeedingPlan {
                panic!("the interrupted action must not start feeding")
            }
        }
        let mut set = crate::cards::verified_basic_card_set(2).unwrap();
        set.definitions.extend(
            crate::cards::verified_band_c_cards()
                .into_iter()
                .filter(|card| card.id == "C126"),
        );
        let minor = set
            .definitions
            .iter()
            .find(|card| card.kind == CardKind::MinorImprovement)
            .unwrap()
            .id
            .clone();
        let mut game = after_opening_occupation(2, &minor, "C126", set);
        for space in [
            Space::GrainSeeds,
            Space::DayLaborer,
            Space::GrainSeeds,
            Space::Fishing,
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
            Space::MeetingPlace,
            Space::ClayPit,
            Space::Fishing,
            Space::Fishing,
            Space::ClayPit,
            Space::ReedBank,
        ] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert_eq!((game.public.round, game.public.active_player), (4, 0));
        let action = Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        };
        assert!(game.will_harvest_after_work());
        assert!(!CustomHarvest.permits_default_resume_harvest());
        assert!(matches!(
            game.clone().apply_with_decisions(action.clone()).unwrap(),
            crate::pending::Transition::Paused(offer)
                if matches!(&offer.kind, crate::pending::PendingKind::ChooseTriggerOrder { triggers, .. } if triggers.iter().any(|(id, _, _)| id == "C126"))
        ));
        let saved = game.save_json().unwrap();
        assert!(apply_policy_action(&mut game, action, &CustomHarvest).is_err());
        assert_eq!(game.save_json().unwrap(), saved);
    }

    #[test]
    fn e122_chains_with_another_players_e144_gain() {
        use crate::pending::{PendingKind, PendingResolution, Transition};
        let mut game = e122_before_improvement(3, "B053");
        game.public.players[0].supply.grain = 1;
        let action = Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "B053".into(),
            },
        };
        let policy = &crate::harvest::SimpleHarvestDetails;
        let mut human = game.clone();
        let mut step = human
            .apply_with_plans(action.clone(), None, None, policy)
            .unwrap();
        let mut saw_gain = false;
        let mut saw_salesman = false;
        while let Transition::Paused(offer) = step {
            let answer = match &offer.kind {
                PendingKind::ChooseGain {
                    source_card,
                    options,
                } if source_card == "E122" => {
                    assert!(!saw_gain);
                    saw_gain = true;
                    assert!(offer.kind.default_resolution().is_none());
                    PendingResolution::ChooseGain {
                        chosen: options
                            .iter()
                            .find(|c| c.good == Good::Wood)
                            .unwrap()
                            .clone(),
                    }
                }
                PendingKind::ChooseGain { source_card, .. } if source_card == "E144" => {
                    assert_eq!(offer.player, 1);
                    assert!(!saw_salesman);
                    saw_salesman = true;
                    offer.headless_default_resolution().unwrap()
                }
                _ => offer.headless_default_resolution().unwrap(),
            };
            step = human.resolve_pending_and_resume(answer).unwrap();
        }
        assert!(saw_gain && saw_salesman);
        apply_policy_action(&mut game, action, policy).unwrap();
        assert_eq!(game.save_json().unwrap(), human.save_json().unwrap());
    }

    #[test]
    fn e122_cpu_records_its_own_gain_without_removing_the_human_choice() {
        use crate::pending::{PendingKind, PendingResolution, Transition};
        let mut original = e122_before_improvement(2, "A016");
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
    fn e125_lessons_policies_supply_the_mandatory_building_resource() {
        let set = crate::cards::card_set_for_game(2, true);
        let mut game = Game::with_cards(Config::default(), set).unwrap();
        let seat = game.public.active_player;
        // Leave only the real E125 in the acting seat's hand. Keep every
        // other card in the partition so the engine can validate the play.
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != "E125");
        }
        game.cards.undealt.retain(|id| id != "E125");
        game.cards.undealt.append(&mut game.cards.hands[seat]);
        game.cards.hands[seat].push("E125".into());
        let obs = game.observation(seat).unwrap();
        let action = SimpleDetails.produce(&obs, Space::Lessons).unwrap();
        assert_eq!(
            action.detail,
            Detail::PlayOccupationChoice {
                card_id: "E125".into(),
                option: 0,
            }
        );
        let ranked = CardChoiceDetails.produce(&obs, Space::Lessons).unwrap();
        assert_eq!(ranked, action);
        let wood = game.public.players[seat].supply.wood;
        let quota = game.public.work_quota[seat];
        game.apply(action).unwrap();
        assert_eq!(game.public.players[seat].supply.wood, wood + 1);
        assert_eq!(game.public.work_quota[seat], quota + 1);
        game.validate().unwrap();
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
    fn cultivation_details_decline_when_only_card_fields_can_sow() {
        // The engine keeps Cultivation legal through the card-field branch of
        // `can_sow` (E072-style virtual fields) even when no farmyard cell can
        // be plowed and no farmyard field can be sown. The automatic detail
        // generator can only express farmyard targets, so it must decline
        // instead of producing the empty Cultivate detail the engine rejects
        // with "must cultivate" (the paired_eval_draft replay failure, and the
        // m7 seeded performance wave's "policy action Cultivation failed").
        let set = crate::cards::card_set_for_game(2, true);
        let mut game = Game::with_cards(Config::default(), set).unwrap();
        let seat = game.public.active_player;
        {
            let player = &mut game.public.players[seat];
            // No plow target and no farmyard sow slot: every farmyard cell
            // holds a planted field (neither an empty plow site nor an open
            // `crop: None` slot).
            for cell in player.farm.iter_mut() {
                cell.tile = Tile::Field {
                    crop: Some(Crop::Grain),
                    remaining: 3,
                };
            }
            player.supply.grain = 1;
            crate::card_field::register_card_field(
                player,
                crate::card_field::CardFieldSpec::standard("E072"),
            )
            .unwrap();
            player.played_cards.push("E072".into());
        }
        // Cultivation is a revealed round space, not an always-open board
        // space; reveal it so the engine legality below is meaningful.
        if !game
            .public
            .revealed
            .contains(&crate::model::RoundCard::Cultivation)
        {
            game.public
                .revealed
                .push(crate::model::RoundCard::Cultivation);
        }
        assert!(game.legal_spaces().contains(&Space::Cultivation));
        let observation = game.observation(seat).unwrap();
        assert!(SimpleDetails
            .produce(&observation, Space::Cultivation)
            .is_none());
    }

    #[test]
    fn pioneering_spirit_decline_stays_out_of_the_automatic_choice() {
        // D023 開拓者の魂: the owner-only space is listed through its whole
        // R3-5 window (engine legality is ownership + round + occupancy), but
        // its only action there is the plain Renovation, so an owner who can
        // pay no renovation quote holds a space whose details the automatic
        // generator cannot produce. The automatic decision must skip the
        // declined space instead of aborting the whole game with "detail
        // policy declined" (the m7 seeded performance wave and the seed-901
        // benchmark pin both aborted there before the fix).
        let set = crate::cards::card_set_for_game(2, true);
        let mut game = Game::with_cards(Config::default(), set).unwrap();
        let seat = game.public.active_player;
        {
            let player = &mut game.public.players[seat];
            player.played_cards.push("D023".into());
            // Renovation needs 1 reed plus the target materials; with no reed
            // and no substitute improvement every quote is unaffordable.
            player.supply.reed = 0;
            player.supply.clay = 0;
            player.supply.stone = 0;
        }
        game.public.round = 3;
        assert!(game.legal_spaces().contains(&Space::PioneeringSpirit));
        let observation = game.observation(seat).unwrap();
        assert!(SimpleDetails
            .produce(&observation, Space::PioneeringSpirit)
            .is_none());
        let legal = game.legal_spaces();
        // A policy that would take the declined space whenever the engine
        // offers it: before the fix this decision aborted the game with
        // "detail policy declined" exactly like the seeded m7 benchmark.
        struct PrefersPioneeringSpirit;
        impl SpacePolicy for PrefersPioneeringSpirit {
            fn select(
                &self,
                _: &Observation,
                legal: &[Space],
                _: &mut ChaCha8Rng,
            ) -> Option<Space> {
                legal
                    .iter()
                    .copied()
                    .find(|&space| space == Space::PioneeringSpirit)
                    .or_else(|| legal.first().copied())
            }
        }
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        let (action, _outcome) = resolve_decision(
            &observation,
            &legal,
            &PrefersPioneeringSpirit,
            &CardChoiceDetails,
            &mut rng,
            None,
        )
        .expect("the declined space must stay out of the automatic choice");
        assert_ne!(action.space, Space::PioneeringSpirit);
        assert!(legal.contains(&action.space));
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

    /// D021 男児希望 regression (PR #3142, "M1/M2/M7 seeded performance"):
    /// the engine resolves a family growth BEFORE paying and playing the
    /// follow-up minor, so a minor whose playability depends on the
    /// post-growth state must be judged against the grown family here too.
    /// With exactly one empty room the growth fills the last room, and
    /// offering D021 (prerequisite `HasEmptyRoom`) as the follow-up minor
    /// made the whole action fail in the engine with "cannot pay card costs
    /// or prerequisites are unmet". The large static priority of a
    /// permission passive (`Passive => horizon * 5`) is what puts D021 above
    /// the offer threshold, so the filter cannot rely on the priority alone.
    #[test]
    fn family_growth_follow_up_minor_is_judged_after_the_growth() {
        let build_game = |rooms: &[usize]| {
            let set = crate::cards::card_set_for_game(2, true);
            assert!(
                set.definition("D021").is_some(),
                "D021 must be registered in the default pool for this fixture"
            );
            let mut game = Game::with_cards(Config::default(), set).unwrap();
            game.public.revealed.push(RoundCard::FamilyGrowthWithRoom);
            game.public.round = 1;
            let seat = game.public.active_player;
            game.cards.hands[seat] = vec!["D021".into()];
            game.cards.undealt.retain(|id| id != "D021");
            for &cell in rooms {
                game.public.players[seat].farm[cell].tile = Tile::Room;
            }
            game.public.players[seat].supply.food = 5;
            game
        };

        // One built room over the two starting rooms: the growth consumes
        // the last empty room, so D021 must not be offered as the follow-up
        // minor and whatever the policy offers must be legal.
        let mut game = build_game(&[1]);
        let seat = game.public.active_player;
        let obs = game.observation(seat).unwrap();
        let action = CardChoiceDetails
            .produce(&obs, Space::FamilyGrowthWithRoom)
            .expect("the policy must still offer a legal family growth");
        assert!(
            !matches!(action.detail, Detail::GrowWithMinor { ref card_id } if card_id == "D021"),
            "a house that the growth fills must not offer D021 as the follow-up minor, got {:?}",
            action.detail
        );
        game.apply(action)
            .expect("the offered action must be legal for the engine");

        // Two built rooms: D021 stays playable after the growth (4 rooms /
        // 3 family), so the policy may offer it and the offer must resolve.
        let mut game = build_game(&[1, 6]);
        let seat = game.public.active_player;
        let obs = game.observation(seat).unwrap();
        let action = CardChoiceDetails
            .produce(&obs, Space::FamilyGrowthWithRoom)
            .expect("the policy must still offer a legal family growth");
        game.apply(action)
            .expect("a follow-up minor with a spare room after the growth is legal");
        assert_eq!(game.public.players[seat].family, 3, "the family grew");
    }
}
