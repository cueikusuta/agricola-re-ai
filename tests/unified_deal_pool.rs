use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::{Config, Game};

#[test]
fn one_pool_respects_player_counts_and_leaves_cardless_deals_unchanged() {
    for players in 2..=4 {
        let set = card_set_for_game(players, true);
        set.validate(players).unwrap();
        for id in ["A040", "B030", "B038", "B100"] {
            assert!(set.definition(id).is_some(), "{id} at {players}");
        }
        for (id, min) in [("A145", 3), ("A157", 4), ("D157", 4)] {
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
        ("A142", 3),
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
            "A090", "A151", "A152", "B097", "B135", "C064", "C003", "D160", "E160",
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
            set.definition("B106").is_some(),
            "keep the live round-start card"
        );
    }
}

#[test]
fn d127_is_catalogued_but_not_dealt_until_the_personal_space_is_live() {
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
        assert!(card_set_for_game(players, true)
            .definition("D127")
            .is_none());
    }
}

#[test]
fn d027_remains_catalogued_without_being_dealt_until_the_exchange_is_wired() {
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
        assert!(card_set_for_game(players, true)
            .definition("D027")
            .is_none());
    }
}
