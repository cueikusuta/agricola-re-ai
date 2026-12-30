//! Unit tests extracted from `src/cards/mod.rs` (Issue #2113).

#[cfg(test)]
mod card_prerequisite_tests {
    use super::super::*;

    fn prerequisite_card(rule: CardRequirement) -> (CardSet, CardDefinition) {
        let card = CardDefinition {
            use_limit: None,
            id: "check".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::Prerequisite { rule }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        };
        (
            CardSet {
                definitions: vec![card.clone()],
            },
            card,
        )
    }

    #[test]
    fn unrepresentable_costs_reject_play_before_any_payment() {
        for (cost, fee) in [
            (vec![(Good::Food, u32::MAX)], 1),
            (vec![(Good::Wood, u32::MAX), (Good::Wood, 1)], 0),
        ] {
            let (mut set, _) = prerequisite_card(CardRequirement::MinimumRound(1));
            set.definitions[0].cost = cost;
            let card = &set.definitions[0];
            let mut p = Player::new(0, 0);
            p.supply.wood = u32::MAX;
            p.supply.food = u32::MAX;
            let before = p.clone();
            let mut hand = vec![card.id.clone()];
            assert!(!can_play(&set, card, &p, 1, fee));
            assert!(play(&set, &mut hand, &mut p, &card.id, card.kind, 1, fee).is_err());
            assert_eq!(p, before);
            assert_eq!(hand, vec![card.id.clone()]);
        }
    }

    #[test]
    fn discounts_apply_once_before_narrowing_and_fee_is_paid_once() {
        let (mut set, _) = prerequisite_card(CardRequirement::MinimumRound(1));
        let card = &mut set.definitions[0];
        card.cost = vec![
            (Good::Wood, u32::MAX),
            (Good::Wood, 1),
            (Good::Stone, 3),
            (Good::Food, 1),
        ];
        card.points = 2;
        let mut p = Player::new(0, 0);
        p.improvement_wood_discount = 1;
        p.stone_cost_discount = 1;
        p.supply.wood = u32::MAX;
        p.supply.stone = 2;
        p.supply.food = 3;
        let mut hand = vec!["check".to_string()];
        play(
            &set,
            &mut hand,
            &mut p,
            "check",
            CardKind::MinorImprovement,
            1,
            2,
        )
        .unwrap();
        assert_eq!((p.supply.wood, p.supply.stone, p.supply.food), (0, 0, 0));
        assert_eq!(p.card_points, 2);
        assert!(hand.is_empty());
    }

    #[test]
    fn occupations_minimum_and_maximum_are_exact() {
        let (mut set, card) = prerequisite_card(CardRequirement::MinimumOccupations(2));
        set.definitions
            .extend(["one", "two"].into_iter().map(|id| CardDefinition {
                use_limit: None,
                id: id.into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            }));
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        p.played_cards.push("one".into());
        assert!(!can_play(&set, &card, &p, 1, 0));
        p.played_cards.push("two".into());
        assert!(can_play(&set, &card, &p, 1, 0));
        let (_, too_many) = prerequisite_card(CardRequirement::MaximumOccupations(1));
        assert!(!can_play(&set, &too_many, &p, 1, 0));
    }

    #[test]
    fn five_sheep_required_for_a038() {
        let set = CardSet {
            definitions: verified_scoring_cards(2),
        };
        let card = set.definition("A038").unwrap();
        let mut p = Player::new(0, 0);
        p.pet = Some(Animal::Sheep);
        assert!(!can_play(&set, card, &p, 1, 0));
        p.pastures.push(crate::model::Pasture {
            id: 0,
            cells: vec![2, 3, 4],
            animal: Some(Animal::Sheep),
            quantity: 4,
        });
        assert!(can_play(&set, card, &p, 1, 0));
    }

    #[test]
    fn crop_field_prerequisite_counts_only_planted_type() {
        let (set, card) = prerequisite_card(CardRequirement::MinimumCropFields {
            crop: Crop::Grain,
            number: 2,
        });
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        p.farm[3].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        assert!(!can_play(&set, &card, &p, 1, 0));
        p.farm[3].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        assert!(can_play(&set, &card, &p, 1, 0));
    }

    #[test]
    fn c006_stone_fields_count_as_cultivated_until_harvest() {
        // C006 石取り作業: 石を置かれた空き畑は、次フィールドフェイズで
        // 石が収穫されるまで「栽培中」と数えられる。
        let set = CardSet {
            definitions: verified_band_c_cards(),
        };
        let mut p = Player::new(0, 0);
        p.supply.food = 1;
        p.played_cards.push("occ1".to_string());
        let mut set_with_occ = set.clone();
        set_with_occ.definitions.push(CardDefinition {
            use_limit: None,
            id: "occ1".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        p.farm[0].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        assert_eq!(sown_field_count(&p), 1);
        play(
            &set_with_occ,
            &mut vec!["C006".to_string()],
            &mut p,
            "C006",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .unwrap();
        assert_eq!(p.farm[0].field_stones, 1);
        assert_eq!(p.farm[1].field_stones, 1);
        // 1 畑に作物 + 2 畑に石 = 3 畑が栽培中
        assert_eq!(sown_field_count(&p), 3);
        // 収穫で石は消費され、栽培中扱いも解除される
        harvest_field_stones(&set_with_occ, &mut p).unwrap();
        assert_eq!(p.farm[0].field_stones, 0);
        assert_eq!(p.farm[1].field_stones, 0);
        assert_eq!(sown_field_count(&p), 1);
    }

    #[test]
    fn minimum_crop_fields_counts_stone_fields_as_cultivated() {
        let (set, card) = prerequisite_card(CardRequirement::MinimumCropFields {
            crop: Crop::Grain,
            number: 2,
        });
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        p.farm[0].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        // 1 枚だけでは足りない
        assert!(!can_play(&set, &card, &p, 1, 0));
        // 石を置かれた空き畑も栽培中とみなされ、要件を満たす
        p.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[1].field_stones = 1;
        assert!(can_play(&set, &card, &p, 1, 0));
    }

    #[test]
    fn player_count_requirement_rejected_by_card_set() {
        let mut cards = verified_scoring_cards(3);
        cards.push(CardDefinition {
            use_limit: None,
            id: "extra".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        let set = CardSet { definitions: cards };
        assert!(set.validate(2).is_err());
    }
}

#[cfg(test)]
mod a063_baking_tests {
    use super::super::*;
    #[test]
    fn after_harvest_bread_action_only_and_exact_three_food() {
        let set = CardSet {
            definitions: verified_extra_simple_cards(),
        };
        let mut player = Player::new(0, 0);
        player.played_cards.push("A063".into());
        after_harvest_baking(&set, &mut player, 4, true).unwrap();
        after_harvest_baking(&set, &mut player, 5, false).unwrap();
        after_harvest_baking(&set, &mut player, 6, true).unwrap();
        assert_eq!(player.supply.food, 0);
        for round in [5, 8, 10, 12, 14] {
            after_harvest_baking(&set, &mut player, round, true).unwrap();
        }
        assert_eq!(player.supply.food, 15);
    }
    #[test]
    fn correct_improvement_cost_and_card_points() {
        let set = CardSet {
            definitions: verified_extra_simple_cards(),
        };
        let mut player = Player::new(0, 0);
        player.supply.wood = 2;
        player.supply.stone = 2;
        let mut hand = vec!["A063".into()];
        play(
            &set,
            &mut hand,
            &mut player,
            "A063",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .unwrap();
        assert_eq!(player.card_points, 2);
        assert_eq!(player.supply.wood, 0);
        assert_eq!(player.supply.stone, 0);
    }
}

#[cfg(test)]
mod card_set_content_hash_tests {
    use super::super::*;

    fn card(id: &str, kind: CardKind, points: i32) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.into(),
            kind,
            cost: Vec::new(),
            points,
            effects: vec![CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }
    }

    #[test]
    fn empty_and_populated_sets_have_distinct_hashes() {
        let empty = CardSet::default();
        let one = CardSet {
            definitions: vec![card("X1", CardKind::Occupation, 1)],
        };
        assert_eq!(empty.content_hash().len(), 64);
        assert_ne!(empty.content_hash(), one.content_hash());
        // Deterministic across calls.
        assert_eq!(one.content_hash(), one.content_hash());
    }

    #[test]
    fn hash_ignores_definition_order_but_tracks_every_field() {
        let a = card("X1", CardKind::Occupation, 1);
        let b = card("X2", CardKind::MinorImprovement, 2);
        let forward = CardSet {
            definitions: vec![a.clone(), b.clone()],
        };
        let reverse = CardSet {
            definitions: vec![b.clone(), a.clone()],
        };
        assert_eq!(forward.content_hash(), reverse.content_hash());

        // Each individual field change must change the hash.
        let mut renamed = a.clone();
        renamed.id = "X9".into();
        let mut rekinded = a.clone();
        rekinded.kind = CardKind::MinorImprovement;
        let mut rescored = a.clone();
        rescored.points = 7;
        let mut recosted = a.clone();
        recosted.cost = vec![(Good::Wood, 2)];
        let mut reeffected = a.clone();
        reeffected.effects = vec![CardEffect::EndGameBonus {
            rule: ScoreBonusRule::PastureArea,
        }];
        for changed in [renamed, rekinded, rescored, recosted, reeffected] {
            let other = CardSet {
                definitions: vec![changed],
            };
            assert_ne!(
                forward.content_hash(),
                other.content_hash(),
                "a changed field must change the deck hash"
            );
        }
    }

    #[test]
    fn verified_two_player_pool_hashes_stably() {
        let first = verified_basic_card_set(2).unwrap();
        let second = verified_basic_card_set(2).unwrap();
        assert!(!first.definitions.is_empty());
        assert_eq!(first.content_hash(), second.content_hash());
        // The hash must not depend on how the pool was assembled.
        let mut shuffled = first.clone();
        shuffled.definitions.reverse();
        assert_eq!(first.content_hash(), shuffled.content_hash());
    }
}

#[cfg(test)]
mod p1_2_repro_tests {
    use super::super::*;
    use crate::card_pool::builtin_implemented_cards;
    use crate::model::Good;

    #[test]
    fn repro_builtin_vs_registry_count() {
        let builtin = builtin_implemented_cards();
        let registry = default_registry();

        println!("builtin_implemented_cards count: {}", builtin.len());
        println!("registry count: {}", registry.len());

        let builtin_ids: std::collections::BTreeSet<_> =
            builtin.iter().map(|c| c.id.clone()).collect();
        let registry_ids: std::collections::BTreeSet<_> =
            registry.iter().map(|c| c.external_id.clone()).collect();

        let missing: Vec<_> = registry_ids.difference(&builtin_ids).collect();
        let extra: Vec<_> = builtin_ids.difference(&registry_ids).collect();

        println!("Missing from builtin: {:?}", missing);
        println!("Extra in builtin: {:?}", extra);

        // Both must carry exactly the same catalog. The hard count is
        // intentionally not pinned: the implemented catalog grows as cards
        // land on main (65 at the original P1-2 audit, 75 after the M7-C
        // implementation wave merged there); what must not drift is the
        // builtin/registry identity itself.
        assert_eq!(
            builtin.len(),
            registry.len(),
            "builtin_implemented_cards and registry must cover the same cards"
        );
        assert!(
            missing.is_empty(),
            "builtin should not miss any registry cards"
        );
        assert!(extra.is_empty(), "builtin should not have extra cards");
    }

    #[test]
    fn debug_four_player_minor_improvements() {
        // Informational: the 4-player experimental pool deals partial hands because
        // the minor improvement count is below 7*4=28. This test documents the
        // current count without enforcing a specific number (which would brittle).
        let registry = default_registry();
        let pool = crate::registry::CardPool::new(&registry, 4);
        let minor_ids: Vec<_> = pool.eligible_kind(&registry, CardKind::MinorImprovement);
        println!(
            "4p experimental minors (implemented catalog): {}",
            minor_ids.len()
        );
        // No assertion - this is an informational test only
    }

    #[test]
    fn repro_card_set_for_game_validate() {
        for players in [2, 3, 4] {
            for experimental in [false, true] {
                let set = card_set_for_game(players, experimental);
                let occ = set
                    .definitions
                    .iter()
                    .filter(|c| c.kind == CardKind::Occupation)
                    .count();
                let minor = set
                    .definitions
                    .iter()
                    .filter(|c| c.kind == CardKind::MinorImprovement)
                    .count();
                let result = set.validate(players);
                println!(
                    "card_set_for_game({}, {}): {} ({} cards, occ={}, minor={})",
                    players,
                    experimental,
                    if result.is_ok() { "OK" } else { "FAIL" },
                    set.definitions.len(),
                    occ,
                    minor
                );
                if let Err(e) = &result {
                    println!("  Error: {}", e);
                }
                // After fix, all should pass
                assert!(
                    result.is_ok(),
                    "card_set_for_game({}, {}) should validate: {}",
                    players,
                    experimental,
                    result.unwrap_err()
                );
            }
        }
    }

    #[test]
    fn repro_b121_effects_per_player_count() {
        for players in [2, 3, 4] {
            let set = card_set_for_game(players, true);
            if let Some(b121) = set.definition("B121") {
                let active: Vec<_> = b121
                    .effects
                    .iter()
                    .filter(|e| !matches!(e, CardEffect::Prerequisite { .. }))
                    .collect();
                let has_claypit = b121.effects.iter().any(|e| matches!(e, CardEffect::AfterWorkerGain { space, .. } if *space == Space::ClayPit));
                println!(
                    "B121 at {} players: {} total effects ({} active), has ClayPit: {}",
                    players,
                    b121.effects.len(),
                    active.len(),
                    has_claypit
                );

                if players == 2 {
                    assert_eq!(
                        active.len(),
                        2,
                        "B121 at 2 players should have 2 active effects"
                    );
                    assert!(!has_claypit, "B121 at 2 players should NOT have ClayPit");
                } else {
                    assert_eq!(
                        active.len(),
                        3,
                        "B121 at {} players should have 3 active effects",
                        players
                    );
                    assert!(
                        has_claypit,
                        "B121 at {} players should have ClayPit",
                        players
                    );
                }
            } else {
                panic!("B121 at {} players: NOT FOUND", players);
            }
        }
    }

    #[test]
    fn repro_b102_per_player_count() {
        for players in [2, 3, 4] {
            let set = card_set_for_game(players, true);
            if let Some(b102) = set.definition("B102") {
                let active: Vec<_> = b102
                    .effects
                    .iter()
                    .filter(|e| !matches!(e, CardEffect::Prerequisite { .. }))
                    .collect();
                println!(
                    "B102 at {} players: {} total effects ({} active)",
                    players,
                    b102.effects.len(),
                    active.len()
                );

                match players {
                    2 => {
                        assert_eq!(active.len(), 1);
                        assert!(matches!(
                            &active[0],
                            CardEffect::OnPlayGain {
                                good: Good::Clay,
                                amount: 3
                            }
                        ));
                    }
                    3 => {
                        assert_eq!(active.len(), 1);
                        assert!(matches!(
                            &active[0],
                            CardEffect::OnPlayGain {
                                good: Good::Reed,
                                amount: 2
                            }
                        ));
                    }
                    4 => {
                        // 4 players: Sheep 2 through the existing OnPlayGainAnimal
                        // on-play auto-placement path (C083's vocabulary).
                        assert_eq!(active.len(), 1);
                        assert!(matches!(
                            &active[0],
                            CardEffect::OnPlayGainAnimal {
                                animal: Animal::Sheep,
                                amount: 2
                            }
                        ));
                    }
                    _ => {}
                }
            } else {
                panic!("B102 at {players} players: NOT FOUND (must exist at 2/3/4)");
            }
        }
    }

    /// Pinned per-player-count registry projections, used instead of the raw
    /// cards.rs catalog effects when the two legitimately diverge:
    /// - Registry-merge forms (B121/B102 via `merge_card_variants`) carry
    ///   player-count prerequisite guards that the raw variants do not.
    /// - Guard-run cards (D035, B035) keep every printed player-count run in
    ///   the raw count-independent definition, while the registry projection
    ///   keeps only the run for the active player count (run grammar,
    ///   `project_effects_for_players`).
    fn pinned_registry_effects(players: usize, id: &str) -> Option<Vec<CardEffect>> {
        let gain = |space: Space, good: Good, amount: u32| CardEffect::AfterWorkerGain {
            space,
            good,
            amount,
        };
        match id {
            "B102" => match players {
                2 => Some(vec![
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MinimumPlayers(2),
                    },
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MaximumPlayers(2),
                    },
                    CardEffect::OnPlayGain {
                        good: Good::Clay,
                        amount: 3,
                    },
                ]),
                3 => Some(vec![
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MinimumPlayers(3),
                    },
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MaximumPlayers(3),
                    },
                    CardEffect::OnPlayGain {
                        good: Good::Reed,
                        amount: 2,
                    },
                ]),
                4 => Some(vec![
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MinimumPlayers(4),
                    },
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MaximumPlayers(4),
                    },
                    CardEffect::OnPlayGainAnimal {
                        animal: Animal::Sheep,
                        amount: 2,
                    },
                ]),
                _ => None,
            },
            "B121" => Some({
                let mut effects = vec![
                    gain(Space::Forest, Good::Clay, 1),
                    gain(Space::ReedBank, Good::Clay, 1),
                ];
                if players >= 3 {
                    effects.push(CardEffect::Prerequisite {
                        rule: CardRequirement::MinimumPlayers(3),
                    });
                    effects.push(gain(Space::ClayPit, Good::Clay, 1));
                }
                effects
            }),
            "D035" => match players {
                2 => Some(vec![
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MinimumPlayers(2),
                    },
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MaximumPlayers(2),
                    },
                    CardEffect::EndGameBonus {
                        rule: ScoreBonusRule::LivestockThresholds(5),
                    },
                ]),
                3 => Some(vec![
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MinimumPlayers(3),
                    },
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MaximumPlayers(3),
                    },
                    CardEffect::EndGameBonus {
                        rule: ScoreBonusRule::LivestockThresholds(4),
                    },
                ]),
                4 => Some(vec![
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MinimumPlayers(4),
                    },
                    CardEffect::EndGameBonus {
                        rule: ScoreBonusRule::LivestockThresholds(3),
                    },
                ]),
                _ => None,
            },
            // B035 装蹄刀: the raw band-B definition keeps the printed
            // 1-6-player sheep-threshold table as guarded runs; the registry
            // projection keeps only the active player count's run (same
            // guard-run shape as D035).
            "B035" => match players {
                2 => Some(vec![
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MinimumPlayers(2),
                    },
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MaximumPlayers(2),
                    },
                    CardEffect::AfterAnimalAcquisitionBonusPoints {
                        animal: Animal::Sheep,
                        threshold: 8,
                        points: 2,
                        food: 0,
                    },
                ]),
                3 => Some(vec![
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MinimumPlayers(3),
                    },
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MaximumPlayers(3),
                    },
                    CardEffect::AfterAnimalAcquisitionBonusPoints {
                        animal: Animal::Sheep,
                        threshold: 7,
                        points: 2,
                        food: 0,
                    },
                ]),
                4 => Some(vec![
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MinimumPlayers(4),
                    },
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MaximumPlayers(4),
                    },
                    CardEffect::AfterAnimalAcquisitionBonusPoints {
                        animal: Animal::Sheep,
                        threshold: 6,
                        points: 2,
                        food: 0,
                    },
                ]),
                _ => None,
            },
            _ => None,
        }
    }

    #[test]
    fn repro_all_cards_per_player_count_parity() {
        use std::collections::BTreeMap;

        let registry = default_registry();
        // 実測 @ b10a61a: デフォルトレジストリ = 77 枚
        // (2026-11-21 の Actions main+A109 マージビルドでは 78 枚)。
        // 総数は main のカード追加で変動しうるためここでは固定しない: 主アサーションは下の
        // field-parity ループ（cards.rs 生定義 vs registry 投影の id/kind/cost/points/effects、
        // 欠落・過剰ゼロ）であり、レジストリ組込自体は repro_builtin_vs_registry_count で
        // builtin_implemented_cards との一致を別途保証する。
        let _ = registry.len();

        // cards.rs 生カタログ: external_id -> (person count -> raw CardDefinition)
        let mut catalog: BTreeMap<String, BTreeMap<usize, CardDefinition>> = BTreeMap::new();
        let mut insert_cards = |players: usize, cards: &[CardDefinition]| {
            for card in cards {
                let entry = catalog.entry(card.id.clone()).or_default();
                // A122 (PR #3282) is intentionally collected by two pools
                // (verified_worker_bonus_cards reuses its per-card
                // definition and verified_band_a_cards chains it); an
                // identical re-insert is the same raw definition, so only
                // a *divergent* duplicate is a catalog error.
                if let Some(existing) = entry.get(&players) {
                    assert_eq!(
                        existing, card,
                        "cards.rs catalog duplicate: {} at {players} players",
                        card.id
                    );
                } else {
                    entry.insert(players, card.clone());
                }
            }
        };
        for players in [2usize, 3, 4] {
            insert_cards(players, &verified_scoring_cards(players));
            insert_cards(players, &verified_minor_worker_cards(players));
            insert_cards(players, &verified_worker_bonus_cards(players));
            insert_cards(players, &verified_simple_occupations(players));
            insert_cards(players, &verified_multiplayer_passive_cards(players));
            // C154: the 4+ player C-deck occupation (empty below 4).
            insert_cards(players, &verified_band_c_high_count_cards(players));
            insert_cards(players, &verified_band_e_high_count_cards(players));
        }
        let count_independent: [Vec<CardDefinition>; 21] = [
            verified_immediate_resource_cards(),
            verified_round_and_harvest_cards(),
            verified_passive_cards(),
            verified_extra_simple_cards(),
            // Chapter 1 round-start cards (A090/A151/A152/B097/B106/B135/C064)
            verified_round_start_cards(),
            // Chapter 2 round-start / preparation-phase / work-phase-start
            // cards (A076/A096/B070/B089/B110/B116/C103/E102) — mirrors
            // build_default_registry's independent_cards collection.
            verified_round_start_phase_cards(),
            verified_band_a_cards(),
            verified_band_b_cards(),
            verified_band_c_cards(),
            verified_band_d_cards(),
            verified_band_d_three_plus_player_cards(),
            verified_band_e_cards(),
            // B-deck chapter 1: after_worker_space simple gain cards
            // (B017/B047/B051/B060/B063) — mirrors build_default_registry's
            // independent_cards collection (not in the verified 2p preset).
            verified_b_afterworker_simple_cards(),
            // on_play build_stable cards (A001/C002/E001)
            verified_build_stable_cards(),
            // B-deck chapter 1: on-play simple cards (B002/B003/B005/B008/B009)
            verified_b_onplay_simple_cards(),
            verified_after_worker_space_cards(),
            // Common animal-holding infrastructure (see card_animal_hold) —
            // mirrors build_default_registry's independent_cards collection.
            verified_animal_holding_cards(),
            // On-card counter accumulation/refill/spend cards (PR #709) —
            // mirrors build_default_registry's independent_cards collection.
            verified_band_b_counter_cards(),
            verified_band_c_counter_cards(),
            verified_band_d_counter_cards(),
            verified_band_e_counter_cards(),
        ];
        for cards in count_independent {
            for players in [2usize, 3, 4] {
                insert_cards(players, &cards);
            }
        }

        for players in [2usize, 3, 4] {
            let live_mechanism_cards: Vec<_> = new_mechanism_card_definitions(players)
                .into_iter()
                .filter(|card| {
                    matches!(card.id.as_str(), "A040" | "B030" | "B038" | "B100" | "E036")
                })
                .collect();
            insert_cards(players, &live_mechanism_cards);
        }

        for players in [2usize, 3, 4] {
            let pool = CardPool::new(&registry, players);
            let set = card_set_for_game(players, true);
            assert!(
                set.validate(players).is_ok(),
                "card_set_for_game({players}, true) must validate"
            );

            let occ = set
                .definitions
                .iter()
                .filter(|c| c.kind == CardKind::Occupation)
                .count();
            let minor = set
                .definitions
                .iter()
                .filter(|c| c.kind == CardKind::MinorImprovement)
                .count();
            // 実測 @ b10a61a: 2p = 72 枚 (occ 34 / minor 38)、3p = 76 枚 (occ 38 / minor 38)、
            // 4p = 76 枚 (occ 38 / minor 38)。main のカード追加（2026-11-21 の Actions マージ
            // ビルドでは A109 により 73/77/77）で変動しうるため、ここでは総数を固定しない。
            // 主アサーションは下の field-parity ループ（cards.rs 生定義 vs registry 投影の
            // id/kind/cost/points/effects、欠落・過剰ゼロ）であり、数はコメントの
            // 実測値を参照する。
            let _ = (occ, minor);

            // --- cards.rs 生定義 vs registry 投影 (id, kind, cost, points, effects) ---
            for (id, raw_by_count) in &catalog {
                let Some(raw) = raw_by_count.get(&players) else {
                    continue;
                };
                let reg = registry.get_by_external(id).unwrap_or_else(|| {
                    panic!("{id} is in the cards.rs catalog but missing from the default registry")
                });
                let def = reg.to_card_definition();
                assert_eq!(def.kind, raw.kind, "{id} kind mismatch at {players}p");
                assert_eq!(def.cost, raw.cost, "{id} cost mismatch at {players}p");
                assert_eq!(def.points, raw.points, "{id} points mismatch at {players}p");

                if pool.contains(reg.id) {
                    let expected_effects =
                        pinned_registry_effects(players, id).unwrap_or_else(|| raw.effects.clone());
                    let actual_effects = reg.to_card_definition_for_players(players).effects;
                    assert_eq!(
                        actual_effects, expected_effects,
                        "{id} effects at {players}p diverge from the cards.rs raw definition \
                     (registry-merge forms B121/B102 are pinned exceptions)"
                    );
                }
            }

            // --- registry プール eligibility vs cards.rs カタログ ---
            let mut unexpected_eligible = Vec::new();
            for reg in registry.iter() {
                let in_catalog = catalog
                    .get(&reg.external_id)
                    .map(|raw_by_count| raw_by_count.contains_key(&players))
                    .unwrap_or(false);
                if pool.contains(reg.id) && !in_catalog {
                    unexpected_eligible.push(reg.external_id.clone());
                }
            }
            assert!(
            unexpected_eligible.is_empty(),
            "registry-eligible but absent from cards.rs catalog at {players}p: {unexpected_eligible:?}"
        );

            let ineligible: Vec<_> = registry
                .iter()
                .filter(|c| !pool.contains(c.id))
                .map(|c| c.external_id.clone())
                .collect();
            println!("{players}p pool-ineligible cards: {ineligible:?}");
        }

        // 修正1: `filter_effects_for_players` を run-grammar に統一後の 2p 投影。
        // 統一前は A155 -> [Grain@TravelingPlayers]、B144 -> [Wood@Hollow, Reed@ClayPit] と
        // 守衛直後の1効果のみを守衛して無防備化する設計欠陥があった。正しくは全員 []。
        for id in ["A155", "B142", "B144"] {
            let effects = registry
                .get_by_external(id)
                .unwrap_or_else(|| panic!("{id} missing from registry"))
                .to_card_definition_for_players(2)
                .effects;
            assert!(
            effects.is_empty(),
            "{id} 2-player projection must be [] after unifying with the run grammar, got {effects:?}"
        );
        }

        // 2p プリセットのハッシュは D054（main 側 +1 minor）と D026/E024（本 PR +2 minors）
        // の追加により 39 -> 41 defs（content_hash 再計測済み、意図的変更）。
        // 加えて C013 木製スライドハンマー（PR #487 merge、+1 minor）後に再々計測。
        // PR #452 union（D081/B016/A037、+3 minors: 48 -> 51 defs）後に再計測。
        // PR #472 merge（A025/A026 minors + A085/A087 occupations: 51 -> 55 defs）
        // 後に再計測。
        // A121 の ExtraLessons 非発動化（印刷本文どおり、#2728）後に再計測。
        // 過去の再計測: A121 の ExtraLessons 発火追加、B050 の印刷点・B061 の職業前提の修正。
        let preset = verified_basic_card_set(2).unwrap();
        // PR #671 merge (A040/B030/B038/B100: 55 -> 59 defs) 後に再計測。
        // #782: A042/A077の効果を印刷どおりに修正。59枚のIDと順序は不変。
        // PR #560: A005 は実行時の共通 pass-left 経路で処理する。基本プリセットの
        // 定義直列化は互換のため変更しない（content_hash 不変、59枚のIDと順序も不変）。
        // #2161 removes the 3+ C141 from this preset only (59 -> 58).
        assert_eq!(
            preset.content_hash(),
            "e13f4721358f5cdeba929f37cc96da23ab892ba27573b533d406bae364d36142",
            "2-player preset content hash"
        );

        // 実測の pool 不適格セット @ b10a61a（main 追加で変動可）。
        // 2p: [A133, A143, A155, B142, B144]（A133/A143 は 3人+、A155 は 4人のみ、B142/B144 は 3人+ のみ；
        // Round 2 指摘対象は A155/B142/B144）。3p: [A155] のみ。4p: B102 は sheep2
        // 実装により eligible になり不適格セットから外れた。
        // A109（main 2026-11-21 追加）は全人数 eligible なのでいずれの不適格セットにも入らない。
        // 主アサーションは「cards.rs カタログと registry の person-count 整合」の欠落/過剰ゼロ
        //（上のループの field-parity チェック）であり、総数・不適格セットの厳密な列挙は
        // コメントの実測値を参照する。
        let pool2 = CardPool::new(&registry, 2);
        let ineligible_2: Vec<_> = registry
            .iter()
            .filter(|c| !pool2.contains(c.id))
            .map(|c| c.external_id.clone())
            .collect();
        for id in ["A133", "A143", "A155", "B142", "B144"] {
            assert!(
                ineligible_2.contains(&id.to_string()),
                "{id} must be pool-ineligible at 2 players"
            );
        }
        let pool3 = CardPool::new(&registry, 3);
        let ineligible_3: Vec<_> = registry
            .iter()
            .filter(|c| !pool3.contains(c.id))
            .map(|c| c.external_id.clone())
            .collect();
        assert!(
            ineligible_3.contains(&"A155".to_string()),
            "A155 must be pool-ineligible at 3 players"
        );
        let pool4 = CardPool::new(&registry, 4);
        let ineligible_4: Vec<_> = registry
            .iter()
            .filter(|c| !pool4.contains(c.id))
            .map(|c| c.external_id.clone())
            .collect();
        // B102 女性顧問 is now eligible at 4 players too (4p = Sheep 2 via the
        // existing OnPlayGainAnimal on-play auto-placement path), so it appears
        // in every player-count pool instead of being the only 4p dropout.
        let b102_id = registry
            .card_id("B102")
            .expect("B102 is in the default registry");
        assert!(
            !ineligible_4.contains(&"B102".to_string()),
            "B102 must be pool-eligible at 4 players (4p = sheep 2)"
        );
        assert!(
            pool2.contains(b102_id) && pool3.contains(b102_id) && pool4.contains(b102_id),
            "B102 must be pool-eligible at 2, 3 and 4 players"
        );
    }
}
