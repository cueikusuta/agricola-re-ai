use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::{Config, Game};

#[test]
fn live_action_grants_enter_the_pool_at_every_player_count() {
    for players in 2..=4 {
        let set = card_set_for_game(players, true);
        for id in ["B108", "B120", "E014"] {
            assert!(set.definition(id).is_some(), "{id} at {players}p");
        }
        assert!(set.definition("B092").is_none(), "B092 at {players}p");
        assert!(set.definition("D016").is_some(), "D016 at {players}p");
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
        ("A154", 4),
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
    // A150 joined the deal pool once its Traveling Players offer was wired
    // into live dispatch; it stays 4-player only because the small-theater
    // space exists only on the 4-player board.
    {
        use agricola_re_ai::card_pool::Eligibility;
        let a150 = registry
            .get_by_external("A150")
            .expect("keep the upstream definition");
        for players in 2..=4 {
            assert_eq!(
                a150.review.eligibility_at(players),
                Some(if players >= 4 {
                    Eligibility::Yes
                } else {
                    Eligibility::No
                })
            );
            assert_eq!(
                card_set_for_game(players, true).definition("A150").is_some(),
                players == 4,
                "A150 deal eligibility at {players} players"
            );
        }
    }
}

#[test]
fn unwired_legacy_experimental_cards_remain_in_registry_only() {
    let registry = agricola_re_ai::registry::build_default_registry().unwrap();
    for players in 2..=4 {
        let set = card_set_for_game(players, true);
        for id in [
            "A090", "A151", "B135", "C064", "D160", "E160",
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
fn a037_wired_definition_enters_every_new_deal() {
    use agricola_re_ai::cards::CardEffect;
    use agricola_re_ai::card_pool::Eligibility;
    use agricola_re_ai::model::Good;
    use agricola_re_ai::registry::build_default_registry;

    let registry = build_default_registry().unwrap();
    let card = registry
        .get_by_external("A037")
        .expect("retain the existing Bucksaw definition");
    assert_eq!(card.cost, vec![(Good::Wood, 1)]);
    assert_eq!(card.points, 0);
    assert!(card.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::AfterRenovationOptionalExchange {
            give: Good::Wood,
            give_amount: 1,
            receive: Good::Grain,
            receive_amount: 1,
            bonus_points: 1,
        }
    )));

    for players in 2..=4 {
        assert_eq!(card.review.eligibility_at(players), Some(Eligibility::Yes));
        // The renovation exchange is wired through live dispatch
        // (Issue #2732), so A037 is admitted to the standard deal pools
        // (src/registry.rs `has_unwired_gameplay_effect`).
        let set = card_set_for_game(players, true);
        assert!(set.definition("A037").is_some(), "A037 must be dealt at {players}p once wired");
        set.validate(players).unwrap();
        let config = Config {
            players,
            seed: 23,
            ..Config::default()
        };
        let game = Game::with_cards(config.clone(), set).unwrap();
        let saved = game.save_json().unwrap();
        let loaded = Game::load_json(&saved).unwrap();
        assert_eq!(loaded.cards.hands, game.cards.hands);
        assert_eq!(loaded.save_json().unwrap(), saved);
    }
}
