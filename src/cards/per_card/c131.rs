// C131 Private Teacher - per-card definition (Issue #3513).
// Plain line comments only: this file is pulled in via include! inside a
// generated mod block, where inner doc comments fail with E0753.
//
// Identity (data/bga-card-specs/C131.json): occupation, no play cost,
// 0 printed points, played_area. Eligible at 3 and 4 players only
// (spec bga.eligibility 2:no, 3:yes, 4:yes), carried by a trailing
// MinimumPlayers(3) prerequisite effect.
//
// Deliberately NOT claimed (spec review.unresolved_fields, status stays
// needs_resolution): the after-Grain-Seeds trigger (any Lessons space
// occupied -> may play 1 occupation for 1 food, newly played occupation's
// own Grain-Seeds trigger firing immediately) has no registered predicate
// or CardEffect vocabulary and no engine trigger-ordering support. No
// substitute variant is defined and nothing is faked; the four contract
// cases stay pinned as unresolved below.
//
// Sources (own words; details in spec bga.references): unofficial
// Compendium v4.1 C131 entry and third-party BGA wiki page (unofficial);
// BGA forum thread confirming the immediate-trigger behaviour and a BGA
// bug report on pickup-vs-play ordering (unofficial). No official ruling
// was found for the ordering question; it stays unresolved in the spec.
//
// Spec: data/bga-card-specs/C131.json; contract:
// data/bga-card-tests/C131.json.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};

/// Returns the CardDefinition for C131 (Private Teacher).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C131".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Prerequisite {
            rule: CardRequirement::MinimumPlayers(3),
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, default_registry,
        verified_band_c_cards, CardEffect, CardKind, CardRequirement, CardSet, Good,
        PostPlayDestination,
    };
    use crate::model::{Config, Game, Player};

    const CARD: &str = "C131";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C131.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C131.json"
    ));

    #[test]
    fn c131_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::Prerequisite { rule: CardRequirement::MinimumPlayers(3) }]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C131 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert!(spec["play"]["cost"].as_array().expect("empty cost").is_empty());
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["bga"]["eligibility"]["2"], "no");
        assert_eq!(spec["bga"]["eligibility"]["3"], "yes");
        assert_eq!(spec["bga"]["eligibility"]["4"], "yes");
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_worker_space");
        assert_eq!(effect["steps"][0]["params"]["occupation_food_cost"], 1);

        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("C131 contract");
        let cases: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(
            cases,
            vec![
                "C131-normal",
                "C131-grain-seeds-with-lesson-occupied",
                "C131-no-lesson-occupied",
                "C131-played-occ-triggers-grain-seeds",
            ]
        );
    }

    #[test]
    fn c131_is_collected_exactly_once_into_eligible_pools() {
        assert_eq!(all_per_card_definitions().iter().filter(|c| c.id == CARD).count(), 1);
        assert_eq!(verified_band_c_cards().iter().filter(|c| c.id == CARD).count(), 1);
        assert!(default_registry().get_by_external(CARD).is_some());
        for players in [3usize, 4] {
            let set = card_set_for_game(players, true);
            let card = set.definition(CARD).expect("C131 must join the pool");
            assert_eq!(card.kind, CardKind::Occupation);
            assert_eq!(card.points, 0);
        }
        assert!(card_set_for_game(2, true).definition(CARD).is_none(), "2p pool excludes C131");
    }

    #[test]
    fn c131_play_gated_by_player_count_only() {
        let set = CardSet { definitions: vec![card_definition()] };
        let def = card_definition();
        let mut player = Player::new(0, 0);
        player.supply.set(Good::Food, 0);
        assert!(can_play(&set, &def, &player, 3, 0));
        assert!(can_play(&set, &def, &player, 4, 0));
        // MinimumPlayers is a projection/prerequisite marker consumed by
        // the registry projection, not a can_play gate, so no 2p
        // can_play assertion is made here.
    }

    /// Contract C131-normal: playing has no immediate effect and no cost.
    #[test]
    fn c131_normal_play_has_no_immediate_effect() {
        let set = CardSet { definitions: vec![card_definition()] };
        let mut player = Player::new(0, 0);
        let mut hand = vec![CARD.to_owned()];
        crate::cards::play(&set, &mut hand, &mut player, CARD, CardKind::Occupation, 3, 0)
            .expect("C131 playable at 3 players");
        assert!(hand.is_empty());
        assert!(player.played_cards.iter().any(|id| id == CARD));
        assert_eq!(player.card_points, 0);
    }

    /// The same no-cost play resolves through a live game (the verified
    /// basic set is 2p-only, so this harness runs at 2 players; the 3p
    /// eligibility itself is pinned by the projection test above).
    #[test]
    fn c131_normal_play_in_a_live_game() {
        let mut set = crate::cards::verified_basic_card_set(2).expect("2p base set");
        set.definitions.push(card_definition());
        let mut game = Game::with_cards(
            Config { players: 2, seed: 131, additional_action_space_enabled: false },
            set,
        )
        .expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        let seat = game.public.active_player;
        game.cards.hands[seat].push(CARD.to_owned());
        game.apply(crate::engine::Action {
            space: crate::model::Space::MeetingPlace,
            detail: crate::engine::Detail::PlayOccupation { card_id: CARD.to_owned() },
        })
        .expect("playing C131 in a live game");
        assert!(game.public.players[seat].played_cards.iter().any(|id| id == CARD));
        game.validate().expect("valid state after playing C131");
    }

    /// The Grain-Seeds trigger, its Lessons-occupied condition, the
    /// 1-food occupation play and the immediate re-trigger stay blocked:
    /// no existing predicate/variant expresses them and no engine path
    /// resolves them. Nothing is faked; the spec keeps both items open.
    #[test]
    fn c131_grain_seeds_trigger_stays_recorded_as_unresolved() {
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C131 spec JSON");
        assert_eq!(spec["review"]["status"], "needs_resolution");
        let unresolved: Vec<&str> = spec["review"]["unresolved_fields"]
            .as_array()
            .expect("unresolved_fields")
            .iter()
            .map(|item| item.as_str().expect("unresolved field text"))
            .collect();
        assert_eq!(unresolved.len(), 2);
        assert!(unresolved.iter().any(|t| t.contains("Lessons")), "predicate stays open");
        assert!(unresolved.iter().any(|t| t.contains("trigger-ordering")), "ordering stays open");
        assert_eq!(spec["review"]["implementation_status"], "not_started");
        let ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        for required in ["C131-normal", "C131-grain-seeds-with-lesson-occupied", "C131-no-lesson-occupied", "C131-played-occ-triggers-grain-seeds"] {
            assert!(ids.contains(&required));
        }
    }
}
