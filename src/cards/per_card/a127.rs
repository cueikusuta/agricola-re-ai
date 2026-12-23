// A127 間借り人 (Lodger) - per-card definition (Issue #2011).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Authority: `data/bga-card-base-ledger.csv` row A127 `card_text`:
// 「このカードは人物1人分の住む場所になる。ただし、ラウンド9の帰宅フェイズまで。
// もしその時にこの人物の住む場所がない場合、その人物をゲームから取り除く。」
// In our own words: an occupation with no cost and no printed points, usable
// in 3-4 player games only, whose card itself provides 1 person of housing up
// to and including the returning-home phase of round 9. At that expiry, if the
// owner's family exceeds the remaining housing capacity, one excess person is
// removed from the game.
//
// Implementation: `PassiveRule::TemporaryHousing { until_round: 9 }` registers
// a `TemporaryHousingRule` when played on or before round 9. The rule adds +1
// to `effective_housing_capacity` while active and is expired by
// `Game::resolve_temporary_housing_expiries` on the shared round-end boundary
// (`Game::finish_round_end_after_pause`), which clamps `player.family` down to
// the remaining housing capacity when the expiry asks for excess removal.
// Spec: data/bga-card-specs/A127.json, tests: data/bga-card-tests/A127.json.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};

/// Returns the CardDefinition for A127 間借り人 (Lodger).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A127".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            },
            CardEffect::Passive {
                rule: crate::cards::PassiveRule::TemporaryHousing { until_round: 9 },
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, apply_on_play_effects_at_round, can_play, card_set_for_game,
        verified_band_a_cards, CardEffect, CardKind, CardRequirement, CardSet, PassiveRule,
        PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Player, Space, Tile};
    use crate::persistent_effects::{
        can_grow_family_with_room, effective_housing_capacity, register_temporary_housing,
        temporary_housing_bonus, TemporaryHousingRule,
    };

    const CARD: &str = "A127";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A127.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A127.json"
    ));

    #[test]
    fn a127_definition_matches_ledger_spec_and_test_contract() {
        let def = card_definition();
        assert_eq!(def.id, CARD);
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.cost.is_empty());
        assert_eq!(def.points, 0);
        assert!(def.use_limit.is_none());
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            def.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::Passive {
                    rule: PassiveRule::TemporaryHousing { until_round: 9 },
                },
            ]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A127 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["name_ja"], "間借り人");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["bga"]["eligibility"]["2"], "no");
        assert_eq!(spec["bga"]["eligibility"]["3"], "yes");
        assert_eq!(spec["bga"]["eligibility"]["4"], "yes");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert!(spec["review"]["unresolved_fields"]
            .as_array()
            .expect("unresolved_fields")
            .is_empty());

        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("A127 test contract");
        let ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(ids, vec!["A127-normal", "A127-expiry", "A127-kept"]);
    }

    #[test]
    fn a127_is_auto_collected_and_reachable_only_at_three_plus_players() {
        let from_per_card = all_per_card_definitions()
            .into_iter()
            .find(|card| card.id == CARD);
        assert_eq!(from_per_card.as_ref(), Some(&card_definition()));
        assert!(verified_band_a_cards().iter().any(|card| card.id == CARD));
        assert!(card_set_for_game(2, true).definition(CARD).is_none());
        assert!(card_set_for_game(3, true).definition(CARD).is_some());
        assert!(card_set_for_game(4, true).definition(CARD).is_some());

        let raw = CardSet {
            definitions: vec![card_definition()],
        };
        assert!(raw.projected_for_players(2).is_err());
        assert_eq!(raw.projected_for_players(3).unwrap().definitions.len(), 1);
        assert_eq!(raw.projected_for_players(4).unwrap().definitions.len(), 1);

        let set3 = card_set_for_game(3, true);
        let player = Player::new(0, 0);
        assert!(can_play(
            &set3,
            set3.definition(CARD).unwrap(),
            &player,
            1,
            0
        ));
    }

    fn dispatch_a127_play(set: &CardSet, player: &mut Player, round: u8) {
        let mut cards = crate::cards::CardState {
            hands: vec![vec![CARD.to_owned()], vec![]],
            ..Default::default()
        };
        let mut players = vec![player.clone(), Player::new(1, 0)];
        players[0].played_cards.push(CARD.to_owned());
        let mut market = vec![];
        let mut well = std::collections::BTreeMap::new();
        let mut budget = 64u32;
        let mut uses = std::collections::BTreeMap::new();
        let limits = std::collections::BTreeMap::new();
        let mut pending = None;
        crate::card_events::dispatch_play(
            set,
            0,
            CARD,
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
            false,
        )
        .expect("dispatch_play A127");
        assert!(pending.is_none());
        *player = players[0].clone();
    }

    #[test]
    fn a127_dispatch_play_registers_temporary_housing_through_round_9() {
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let mut player = Player::new(0, 0);
        dispatch_a127_play(&set, &mut player, 5);
        assert_eq!(
            player.temporary_housing_rules,
            vec![TemporaryHousingRule::a127_lodger()]
        );
        assert_eq!(temporary_housing_bonus(&player, 5), 1);
        assert_eq!(temporary_housing_bonus(&player, 9), 1);
        assert_eq!(effective_housing_capacity(&player, 9), 3);
        assert!(can_grow_family_with_room(&player, 9));
        player.family = 3;
        assert!(!can_grow_family_with_room(&player, 9));
        assert_eq!(effective_housing_capacity(&player, 10), 2);

        // Playing after the round-9 deadline grants neither housing nor removal.
        let mut late = Player::new(0, 0);
        dispatch_a127_play(&set, &mut late, 10);
        assert!(late.temporary_housing_rules.is_empty());
        assert_eq!(effective_housing_capacity(&late, 10), 2);
    }

    #[test]
    fn a127_legacy_on_play_projection_matches_the_round_aware_dispatcher() {
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let mut on_time = Player::new(0, 0);
        apply_on_play_effects_at_round(&set, &mut on_time, CARD, Some(5)).unwrap();
        assert_eq!(
            on_time.temporary_housing_rules,
            vec![TemporaryHousingRule::a127_lodger()]
        );

        let mut late = Player::new(0, 0);
        apply_on_play_effects_at_round(&set, &mut late, CARD, Some(10)).unwrap();
        assert!(late.temporary_housing_rules.is_empty());
    }

    #[test]
    fn a127_round_9_expiry_and_kept_contract_cases() {
        // A127-expiry: the third family member has no housing left at round 9.
        let mut game = Game::new(Config {
            players: 3,
            ..Config::default()
        });
        register_temporary_housing(
            &mut game.public.players[0],
            TemporaryHousingRule::a127_lodger(),
        );
        game.public.players[0].family = 3;
        game.public.players[0].newborns = 1;
        game.public.round = 9;
        let outcomes = game.resolve_temporary_housing_expiries(9);
        assert_eq!(outcomes.len(), 1);
        assert_eq!(outcomes[0].0, 0);
        assert_eq!(outcomes[0].1.expired_card_ids, vec![CARD.to_owned()]);
        assert_eq!(outcomes[0].1.removed_people, 1);
        assert_eq!(game.public.players[0].family, 2);
        assert_eq!(game.public.players[0].newborns, 1);
        assert_eq!(game.effective_housing_capacity(0), 2);
        assert!(game.resolve_temporary_housing_expiries(9).is_empty());

        // A127-kept: a third physical room houses all three family members.
        let mut kept = Game::new(Config {
            players: 3,
            ..Config::default()
        });
        register_temporary_housing(
            &mut kept.public.players[0],
            TemporaryHousingRule::a127_lodger(),
        );
        kept.public.players[0].family = 3;
        kept.public.players[0].farm[1].tile = Tile::Room;
        kept.public.round = 9;
        let kept_outcomes = kept.resolve_temporary_housing_expiries(9);
        assert_eq!(kept_outcomes.len(), 1);
        assert_eq!(kept_outcomes[0].1.removed_people, 0);
        assert_eq!(kept.public.players[0].family, 3);
        assert_eq!(kept.effective_housing_capacity(0), 3);
    }

    #[test]
    fn a127_expiry_resolution_is_a_noop_without_temporary_housing_rules() {
        let mut game = Game::new(Config::default());
        let before = game.public.clone();
        assert!(game.resolve_temporary_housing_expiries(9).is_empty());
        assert_eq!(game.public, before);
    }

    fn a127_three_player_game() -> Game {
        let set = card_set_for_game(3, true);
        let mut hands = vec![vec![], vec![], vec![]];
        hands[0].push(CARD.to_owned());
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut remaining = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != CARD);
            for hand in &mut hands {
                let filled = usize::from(
                    hand.iter()
                        .any(|id| set.definition(id).is_some_and(|card| card.kind == kind)),
                );
                hand.extend(
                    remaining
                        .by_ref()
                        .take(7 - filled)
                        .map(|card| card.id.clone()),
                );
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 3,
                seed: 2011,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .unwrap()
    }

    #[test]
    fn a127_normal_contract_case_in_a_live_three_player_game() {
        let mut game = a127_three_player_game();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.to_owned(),
            },
        })
        .expect("play A127 in round 1");
        assert_eq!(
            game.public.players[0]
                .played_cards
                .iter()
                .filter(|id| id.as_str() == CARD)
                .count(),
            1
        );
        assert_eq!(
            game.public.players[0].temporary_housing_rules,
            vec![TemporaryHousingRule::a127_lodger()]
        );
        assert_eq!(game.effective_housing_capacity(0), 3);
        assert_eq!(game.effective_housing_capacity(1), 2);
        game.validate().expect("valid game state");
        let restored = Game::load_json(&game.save_json().unwrap()).unwrap();
        assert_eq!(restored.public, game.public);
    }
}
