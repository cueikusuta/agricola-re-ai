use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::{Config, Game};

#[test]
fn live_action_grants_enter_the_pool_at_every_player_count() {
    for players in 2..=4 {
        let set = card_set_for_game(players, true);
        for id in ["B108", "B120", "E014"] {
            assert!(set.definition(id).is_some(), "{id} at {players}p");
        }
        for id in ["B092", "D016"] {
            assert!(set.definition(id).is_none(), "{id} at {players}p");
        }
    }
}

#[test]
fn one_pool_respects_player_counts_and_leaves_cardless_deals_unchanged() {
    for players in 2..=4 {
        let set = card_set_for_game(players, true);
        set.validate(players).unwrap();
        for id in ["A040", "B030", "B038", "B100"] {
            assert!(set.definition(id).is_some(), "{id} at {players}");
        }
        for (id, min) in [
            ("A142", 3),
            ("A145", 3),
            ("A157", 4),
            ("D157", 4),
            ("E095", 2),
        ] {
            assert_eq!(set.definition(id).is_some(), players >= min, "{id}");
        }
        let config = Config {
            players,
            seed: 115,
            ..Config::default()
        };
        let game = Game::with_cards(config.clone(), set).unwrap();
        let save = game.save_json().unwrap();
        assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
        let empty = Game::with_cards(config.clone(), card_set_for_game(players, false)).unwrap();
        assert_eq!(empty.state_hash(), Game::new(config).state_hash());
    }
}

#[test]
fn unwired_tier_three_cards_remain_in_the_registry_without_being_dealt() {
    let registry = agricola_re_ai::registry::build_default_registry().unwrap();
    for (id, min) in [
        ("A128", 3),
        ("A132", 3),
        ("A150", 4),
        ("A154", 4),
        ("A156", 4),
        ("A158", 4),
        ("A160", 4),
        ("C149", 4),
        ("C151", 4),
    ] {
        let card = registry
            .get_by_external(id)
            .expect("keep the upstream definition");
        for players in 2..=4 {
            use agricola_re_ai::card_pool::Eligibility;
            assert_eq!(
                card.review.eligibility_at(players),
                Some(if players >= min {
                    Eligibility::Yes
                } else {
                    Eligibility::No
                })
            );
            assert!(card_set_for_game(players, true).definition(id).is_none());
        }
    }
}

#[test]
fn unwired_legacy_experimental_cards_remain_in_registry_only() {
    let registry = agricola_re_ai::registry::build_default_registry().unwrap();
    for players in 2..=4 {
        let set = card_set_for_game(players, true);
        for id in [
            "A090", "A151", "B135", "C064", "C003", "D160", "E160",
        ] {
            assert!(
                registry.get_by_external(id).is_some(),
                "retain {id} definition"
            );
            assert!(
                set.definition(id).is_none(),
                "do not deal {id} at {players}p"
            );
        }
        assert!(
            set.definition("B097").is_some(),
            "B097 joins the deal pool once its round-start offer is wired (Issue #2742)"
        );
        assert!(
            set.definition("B106").is_some(),
            "keep the live round-start card"
        );
        assert!(registry.get_by_external("A152").is_some());
        assert_eq!(
            set.definition("A152").is_some(),
            players == 4,
            "the implemented returning-home card is dealt only at 4p"
        );
    }
}

#[test]
fn d127_is_dealt_only_with_three_or_more_players() {
    let registry = agricola_re_ai::registry::build_default_registry().unwrap();
    let card = registry
        .get_by_external("D127")
        .expect("retain the definition");
    for players in 2..=4 {
        use agricola_re_ai::card_pool::Eligibility;
        assert_eq!(
            card.review.eligibility_at(players),
            Some(if players >= 3 {
                Eligibility::Yes
            } else {
                Eligibility::No
            }),
        );
        assert_eq!(
            card_set_for_game(players, true)
                .definition("D127")
                .is_some(),
            players >= 3
        );
    }
}

#[test]
fn d027_is_catalogued_with_its_prerequisite_and_dealt_once_the_exchange_is_wired() {
    use agricola_re_ai::card_pool::Eligibility;
    use agricola_re_ai::cards::{CardEffect, CardRequirement};
    let registry = agricola_re_ai::registry::build_default_registry().unwrap();
    let card = registry.get_by_external("D027").expect("retain D027");
    assert_eq!(card.points, 1);
    assert!(card.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::Prerequisite {
            rule: CardRequirement::MinimumOccupations(1)
        }
    )));
    for players in 2..=4 {
        assert_eq!(card.review.eligibility_at(players), Some(Eligibility::Yes));
        // The post-renovation-turn swap (`AfterTurnRetrainingSwapOffer`) is
        // wired through live dispatch, so D027 is admitted to the standard
        // deal pools (src/registry.rs `has_unwired_gameplay_effect`).
        let set = card_set_for_game(players, true);
        assert!(
            set.definition("D027").is_some(),
            "D027 must be dealt at {players}p once the exchange is wired"
        );
    }
}

#[test]
fn a037_empty_definition_is_catalogued_without_entering_new_deals() {
    use agricola_re_ai::card_pool::Eligibility;
    use agricola_re_ai::model::Good;
    use agricola_re_ai::registry::build_default_registry;

    let registry = build_default_registry().unwrap();
    let card = registry
        .get_by_external("A037")
        .expect("retain the existing Bucksaw definition");
    assert_eq!(card.cost, vec![(Good::Wood, 1)]);
    assert_eq!(card.points, 0);
    assert!(card.effects.is_empty());

    for players in 2..=4 {
        assert_eq!(card.review.eligibility_at(players), Some(Eligibility::Yes));
        let new_set = card_set_for_game(players, true);
        assert!(new_set.definition("A037").is_none());
        let config = Config {
            players,
            seed: 23,
            ..Config::default()
        };
        let fresh = Game::with_cards(config.clone(), new_set.clone()).unwrap();
        assert!(!fresh.cards.hands.iter().flatten().any(|id| id == "A037"));

        // Restore the one removed definition in original registry order to
        // reproduce the old deal independently of the new pool filter.
        let mut old_set = new_set;
        old_set.definitions.push(card.to_card_definition());
        old_set
            .definitions
            .sort_by_key(|def| registry.card_id(&def.id).unwrap());
        let old_game = (0..128)
            .map(|seed| {
                Game::with_cards(
                    Config {
                        seed,
                        ..config.clone()
                    },
                    old_set.clone(),
                )
                .unwrap()
            })
            .find(|game| game.cards.hands.iter().flatten().any(|id| id == "A037"))
            .expect("the old deal can contain Bucksaw");
        let saved = old_game.save_json().unwrap();
        let loaded = Game::load_json(&saved).unwrap();
        assert_eq!(loaded.cards.hands, old_game.cards.hands);
        assert_eq!(loaded.save_json().unwrap(), saved);
    }
}
