// C150 Parrot Breeder - per-card definition (Issue #3464).
// Plain line comments only: this file is pulled in via include! inside a
// generated mod block, where inner doc comments fail with E0753.
//
// Printed text (source of truth: data/bga-card-base-ledger.csv row C150
// card_text): on your turn, by paying 1 grain to the general supply, you
// may use the action space the player to your right used on their just-ended
// turn.
//
// Identity (ledger row + data/bga-card-specs/C150.json): occupation, no
// play cost, no printed prerequisite, 0 printed points, post_play
// played_area. Printed for 4 players only (ledger eligible_2/3 = no,
// eligible_4 = yes), declared as the leading MinimumPlayers(4)
// prerequisite exactly like B152/D150/D151: the deal pool takes player-count
// eligibility from the ledger columns, and the prerequisite records the
// same rule on the definition itself.
//
// Effect: on the owner's turn, paying 1 grain lets them place on the space
// the right neighbor just used. Primary: ledger card_text row C150
// (source https://agricola.cloudfree.jp/?p=2939, third-party BGA wiki, not
// official). Secondary (unofficial): Agricola (Revised Edition) Unofficial
// Compendium v4.1 / v9.0 entry C150 - pay 1 grain on your turn to use the
// same action space the player to your right has just used; an empty
// accumulation space may not be used (https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
// and https://alavigne.net/Gaming/Agricola/agricola-comp-v9.0.html).
// No new official Lookout ruling on C150 was found in the web search of
// 2026-12-26; the empty-accumulation exclusion and Meeting Place exclusion
// (no card effect reopens an occupied Meeting Place; Compendium errata)
// are recorded as the level-1 fidelity gaps in the spec JSON.
//
// Mechanism: PassiveRule::ReuseRightNeighborLastSpace is a live marker
// read by engine::c150_shared_space (grain>=1, right-neighbor last space
// from RoundPlacementHistory::previous_turn_player_last_space, used set,
// empty-accumulation and Meeting Place exclusions). passive_shared_space_allowed
// and available_spaces_with_sharing admit that one space; consume_c150_share
// pays the 1 grain at every normal commit site before commit_work_action.
// Right neighbor is the counterclockwise seat (player + n - 1) % n, matching
// post_play_destination::right_neighbor_seat and the foundation test in
// worker_relocation.rs. No per-round cap beyond the own-turn + grain cost
// is printed (docs/rule-decisions.md 2026-12-04 C150 entry).
//
// Registration: build.rs auto-collects this file into
// all_per_card_definitions(); verified_band_* chains every per-card
// definition, so the card joins the pool exactly once (the
// MinimumPlayers(4) prerequisite keeps it out of the 2-/3-player pools).
// Test contract: data/bga-card-tests/C150.json
// (C150-normal, C150-wrong-neighbor, C150-timing-pending,
// C150-no-grain, C150-empty-accumulation, C150-meeting-place).

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PassiveRule, PostPlayDestination};

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C150".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4),
            },
            CardEffect::Passive {
                rule: PassiveRule::ReuseRightNeighborLastSpace,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{all_per_card_definitions, card_set_for_game, CardDefinition, CardEffect, CardKind, CardRequirement, CardSet, PassiveRule, PostPlayDestination};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Space};

    const CARD: &str = "C150";
    const SPEC: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/bga-card-specs/C150.json"));
    const CONTRACT: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/bga-card-tests/C150.json"));

    fn plain_card(id: String, kind: CardKind) -> CardDefinition {
        CardDefinition { use_limit: None, id, kind, cost: vec![], points: 0, effects: vec![], post_play: PostPlayDestination::PlayedArea }
    }

    fn c150_game(seed: u64) -> Game {
        let mut definitions = vec![card_definition()];
        for index in 0..27 {
            definitions.push(plain_card(format!("C150_SCEN_OCC_{index}"), CardKind::Occupation));
        }
        for index in 0..28 {
            definitions.push(plain_card(format!("C150_SCEN_MINOR_{index}"), CardKind::MinorImprovement));
        }
        let set = CardSet { definitions };
        set.validate(4).expect("the C150 scenario set must validate at 4 players");
        let mut game = Game::with_cards(Config { players: 4, seed, additional_action_space_enabled: false }, set).expect("C150 scenario game setup");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.players[1].played_cards.push(CARD.to_owned());
        game.public.players[1].family = 2;
        game.public.work_quota[1] = 2;
        game.public.players[1].supply.grain = 2;
        game
    }

    fn act(game: &mut Game, space: Space) -> Result<crate::pending::Transition, String> {
        game.apply_with_decisions(Action { space, detail: Detail::None }).map_err(|e| e.to_string())
    }

    #[test]
    fn c150_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, Vec::<(Good, u32)>::new());
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(definition.effects, vec![
            CardEffect::Prerequisite { rule: CardRequirement::MinimumPlayers(4) },
            CardEffect::Passive { rule: PassiveRule::ReuseRightNeighborLastSpace },
        ]);
    }

    #[test]
    fn c150_is_collected_by_the_generated_per_card_registration() {
        assert_eq!(all_per_card_definitions().iter().filter(|c| c.id == CARD).count(), 1);
        assert_eq!(all_per_card_definitions().into_iter().find(|c| c.id == CARD).expect("C150 in the per-card collector"), card_definition());
        assert!(card_set_for_game(4, true).definition(CARD).is_some());
        assert!(card_set_for_game(2, true).definition(CARD).is_none());
        assert!(card_set_for_game(3, true).definition(CARD).is_none());
    }

    #[test]
    fn c150_spec_and_contract_stay_named() {
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C150 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["bga"]["eligibility"], serde_json::json!({"2": "no", "3": "no", "4": "yes"}));
        let contract: serde_json::Value = serde_json::from_str(CONTRACT).expect("C150 contract JSON");
        let ids: Vec<&str> = contract["cases"].as_array().expect("contract cases").iter().map(|c| c["id"].as_str().expect("case id")).collect();
        for required in ["C150-normal", "C150-wrong-neighbor", "C150-timing-pending", "C150-no-grain", "C150-empty-accumulation", "C150-meeting-place"] {
            assert!(ids.contains(&required), "{required} must stay");
        }
    }

    #[test]
    fn c150_pays_grain_to_reuse_right_neighbors_space() {
        // Seat 1 owns C150; its right neighbor (counterclockwise, seat 0)
        // just used DayLaborer. Seat 1 sits immediately after seat 0 in turn
        // order, so the normal apply path rotates to seat 1.
        let mut game = c150_game(3464);
        game.public.active_player = 0;
        act(&mut game, Space::DayLaborer).expect("seat 0 uses DayLaborer");
        assert_eq!(game.public.active_player, 1);
        assert!(game.available_spaces().contains(&Space::DayLaborer), "C150 target must be offered");
        let food_before = game.public.players[1].supply.food;
        act(&mut game, Space::DayLaborer).expect("seat 1 reuses DayLaborer via C150");
        assert_eq!(game.public.players[1].supply.grain, 1, "1 grain paid to general supply");
        assert_eq!(game.public.players[1].supply.food, food_before + 2);
        assert_eq!(game.public.space_occupants.get(&Space::DayLaborer).copied(), Some(2));
        game.validate().expect("valid state after C150 reuse");
    }

    #[test]
    fn c150_no_grain_no_reuse() {
        let mut game = c150_game(3465);
        game.public.active_player = 0;
        act(&mut game, Space::DayLaborer).expect("seat 0 uses DayLaborer");
        game.public.players[1].supply.grain = 0;
        assert!(!game.available_spaces().contains(&Space::DayLaborer), "no grain: DayLaborer must not be offered via C150");
        let before = game.public.players[1].supply.grain;
        assert!(act(&mut game, Space::DayLaborer).is_err(), "no grain: reuse must fail");
        assert_eq!(game.public.players[1].supply.grain, before);
        assert_eq!(game.public.space_occupants.get(&Space::DayLaborer).copied(), Some(1));
    }

    #[test]
    fn c150_empty_accumulation_not_reusable() {
        let mut game = c150_game(3466);
        game.public.active_player = 0;
        // Seat 0 takes all Forest wood, leaving the accumulation empty.
        act(&mut game, Space::Forest).expect("seat 0 uses Forest");
        assert_eq!(game.public.active_player, 1);
        assert!(!game.available_spaces().contains(&Space::Forest), "empty accumulation must not be offered via C150");
        assert!(act(&mut game, Space::Forest).is_err(), "empty accumulation reuse must fail");
        assert_eq!(game.public.players[1].supply.grain, 2, "no grain charged on refusal");
    }

    #[test]
    fn c150_meeting_place_not_reusable() {
        let mut game = c150_game(3467);
        game.public.active_player = 0;
        act(&mut game, Space::MeetingPlace).expect("seat 0 uses MeetingPlace");
        assert_eq!(game.public.active_player, 1);
        assert!(!game.available_spaces().contains(&Space::MeetingPlace));
        assert!(act(&mut game, Space::MeetingPlace).is_err(), "Meeting Place reuse must fail");
        assert_eq!(game.public.players[1].supply.grain, 2);
    }

    #[test]
    fn c150_no_right_neighbor_space_no_reuse() {
        let mut game = c150_game(3468);
        // Seat 1 to move first: its right neighbor (seat 0) has placed nothing.
        game.public.active_player = 1;
        assert_eq!(
            game.c150_shared_space(1),
            None,
            "no right-neighbor placement: C150 grants no shared space"
        );
        assert!(act(&mut game, Space::DayLaborer).is_ok(), "plain DayLaborer use stays legal; C150 simply grants nothing extra");
        assert_eq!(game.public.players[1].supply.grain, 2, "no grain charged for a plain use");
    }
}