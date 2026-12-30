// B131 装備品揃え (Equipper) - per-card definition (Issue #3117).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source for this card):
//   「木材の累積スペースを使うたびに、その直後に小さい進歩を1枚出せる。」
// Each time the owner uses a wood accumulation space (Forest / Copse /
// Grove), immediately afterwards they may play 1 minor improvement from
// hand, paying its normal cost and meeting its prerequisites.
//
// Per Compendium v4.1 and BGA #73640 this grant is NOT a "Minor
// Improvement" action (spec `counts_as_minor_improvement_action: false`):
// D131's `allow_major_via_minor` and the other Minor-Improvement-action
// hooks (after_improvement_declined, A109's action gate) never see the
// play, so the engine runs it with `is_improvement_action = false`.
//
// Cost: none, no prerequisite, 0 printed points, played_area destination
// (ledger row B131; data/bga-card-specs/B131.json). The definition is
// auto-collected by build.rs; `verified_band_a_cards()` chains
// `all_per_card_definitions()` and `recorded_player_exclusions()` drops the
// card from the two-player pool (ledger eligible_2=no), so it joins at
// three and four players only.
//
// The grant rides the existing V05 `CardEffect::GrantActionAfterSpace`
// vocabulary (the E115 種の下僕 pair): `handle_grant_action_after_space`
// offers a `PendingKind::GrantedAction` decision whose
// `GrantedActionKind::PlayMinorImprovement` arm is answered with
// `Detail::PlayMinor` and executed by `engine::execute_granted_action` at
// normal cost. Declining, and the one-shot headless path, are no-ops
// through the existing optional-grant resolution.
// Spec: data/bga-card-specs/B131.json; contract cases:
// data/bga-card-tests/B131.json (`B131-forest`, `B131-declined`,
// `B131-other-space`, `B131-not-minor-improvement-action`). The implementation
// and its tests are accepted: the spec is bga_checked / tested and the
// ledger row carries the same status with engine feature
// grant_action_after_space;non_action_minor_play.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Space;
use crate::turn_flow_ops::GrantedActionKind;

/// Returns the CardDefinition for B131 装備品揃え (Equipper).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B131".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::GrantActionAfterSpace {
            spaces: vec![Space::Forest, Space::Copse, Space::Grove],
            action: GrantedActionKind::PlayMinorImprovement,
            optional: true,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardDefinition, CardEffect, CardKind, CardSet,
        ChoiceGainOption, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, RoundCard, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};
    use crate::turn_flow_ops::GrantedActionKind;

    const CARD: &str = "B131";
    const COST_MINOR: &str = "B131_COST_MINOR";
    const CHOICE_MINOR: &str = "B131_CHOICE_MINOR";
    const PROBE_MINOR: &str = "B131_PROBE_MINOR";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B131.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B131.json"
    ));
    const LEDGER: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-base-ledger.csv"
    ));

    fn occ_filler(index: usize) -> String {
        format!("B131_FILLER_OCC_{index}")
    }

    fn min_filler(index: usize) -> String {
        format!("B131_FILLER_MIN_{index}")
    }

    fn game_set() -> CardSet {
        let mut definitions = vec![
            card_definition(),
            CardDefinition {
                use_limit: None,
                id: COST_MINOR.to_string(),
                kind: CardKind::MinorImprovement,
                cost: vec![(Good::Wood, 1)],
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: CHOICE_MINOR.to_string(),
                kind: CardKind::MinorImprovement,
                cost: vec![(Good::Food, 2)],
                points: 0,
                effects: vec![CardEffect::OnPlayChoiceGain {
                    options: vec![
                        ChoiceGainOption {
                            good: Good::Clay,
                            amount: 1,
                            per_animal: None,
                        },
                        ChoiceGainOption {
                            good: Good::Wood,
                            amount: 1,
                            per_animal: None,
                        },
                    ],
                }],
                post_play: PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: PROBE_MINOR.to_string(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::AfterImprovementPlayedGain {
                    good: Good::Food,
                    amount: 1,
                }],
                post_play: PostPlayDestination::PlayedArea,
            },
        ];
        for index in 0..13 {
            definitions.push(CardDefinition {
                use_limit: None,
                id: occ_filler(index),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            });
        }
        for index in 0..11 {
            definitions.push(CardDefinition {
                use_limit: None,
                id: min_filler(index),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            });
        }
        let set = CardSet { definitions };
        set.validate(2)
            .expect("the B131 scenario set must be valid");
        set
    }

    fn game_hands() -> Vec<Vec<String>> {
        let mut seat0 = vec![CARD.to_string()];
        seat0.extend((0..6).map(occ_filler));
        seat0.push(COST_MINOR.to_string());
        seat0.push(CHOICE_MINOR.to_string());
        seat0.push(PROBE_MINOR.to_string());
        seat0.extend((0..4).map(min_filler));
        assert_eq!(seat0.len(), 14, "seat 0 deals seven of each kind");

        let mut seat1: Vec<String> = (6..13).map(occ_filler).collect();
        seat1.extend((4..11).map(min_filler));
        assert_eq!(seat1.len(), 14, "seat 1 deals seven of each kind");

        vec![seat0, seat1]
    }

    fn new_game(start_player: usize) -> Game {
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 11,
                additional_action_space_enabled: false,
            },
            game_set(),
            game_hands(),
            start_player,
        )
        .expect("the B131 scenario game must set up")
    }

    fn ensure_major_improvement_revealed(game: &mut Game) {
        assert_eq!(game.public.round, 1, "swap expects round 1 setup");
        if game.public.revealed.contains(&RoundCard::MajorImprovement) {
            return;
        }
        let hidden_pos = game
            .hidden_round_deck
            .iter()
            .position(|card| *card == RoundCard::MajorImprovement)
            .expect("MajorImprovement must remain in hidden_round_deck");
        // Swap within stage 1 so revealed/deck counts and uniqueness stay valid.
        let previous = game.public.revealed[0];
        game.public.revealed[0] = RoundCard::MajorImprovement;
        game.hidden_round_deck[hidden_pos] = previous;
        game.public.accumulations.remove(&Space::from(previous));
        game.public
            .animal_accumulations
            .remove(&Space::from(previous));
    }

    fn move_to_played(game: &mut Game, player: usize, card_id: &str) {
        let before = game.cards.hands[player].len();
        game.cards.hands[player].retain(|id| id != card_id);
        assert_eq!(
            game.cards.hands[player].len() + 1,
            before,
            "{card_id} must start in seat {player}'s hand"
        );
        game.public.players[player]
            .played_cards
            .push(card_id.to_string());
    }

    /// Seat 0 plays B131 at Lessons (its only occupation window here), then
    /// seat 1 burns its free Grain Seeds turn so seat 0 can act again.
    fn play_b131_then_seat1_filler(game: &mut Game) {
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.to_string(),
            },
        })
        .expect("B131 must play from hand at Lessons");
        assert!(game
            .public
            .players[0]
            .played_cards
            .iter()
            .any(|id| id == CARD));
        assert!(!game.has_pending());
        game.apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .expect("seat 1 must take the free Grain Seeds turn");
    }

    // ---------------- definition / spec / contract / ledger ----------------

    #[test]
    fn b131_definition_matches_the_printed_card_and_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert!(
            !definition
                .effects
                .iter()
                .any(|effect| matches!(effect, CardEffect::Prerequisite { .. })),
            "B131 prints no prerequisite"
        );
        assert_eq!(
            definition.effects,
            vec![CardEffect::GrantActionAfterSpace {
                spaces: vec![Space::Forest, Space::Copse, Space::Grove],
                action: GrantedActionKind::PlayMinorImprovement,
                optional: true,
            }]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B131 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["bga"]["eligibility"]["2"], "no");
        assert_eq!(spec["bga"]["eligibility"]["3"], "yes");
        assert_eq!(spec["bga"]["eligibility"]["4"], "yes");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_worker_space");
        assert_eq!(effect["conditions"][0]["predicate"], "worker_space_used");
        assert_eq!(
            effect["conditions"][0]["params"]["spaces"],
            serde_json::json!(["forest", "copse", "grove"])
        );
        assert_eq!(effect["steps"][0]["operation"], "grant_action");
        assert_eq!(effect["steps"][0]["target"], "owner");
        assert_eq!(effect["steps"][0]["params"]["action"], "minor_improvement");
        assert_eq!(
            effect["steps"][0]["params"]["counts_as_minor_improvement_action"],
            false
        );
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["decision_owner"], "owner");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["implementation_status"], "tested");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));

        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("B131 contract");
        let contract_ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(contract_ids, spec_ids, "spec ids must match the contract");
        assert_eq!(
            contract_ids,
            vec![
                "B131-forest",
                "B131-declined",
                "B131-other-space",
                "B131-not-minor-improvement-action",
            ],
            "the four Issue #3117 contract cases must stay"
        );

        let mut ledger_rows = LEDGER.lines();
        let header = ledger_rows.next().expect("ledger header");
        let columns: Vec<&str> = header.split(',').collect();
        let row = ledger_rows
            .find(|line| line.starts_with("B131,"))
            .expect("B131 ledger row");
        let fields: Vec<&str> = row.split(',').collect();
        let column = |name: &str| {
            columns
                .iter()
                .position(|field| *field == name)
                .unwrap_or_else(|| panic!("missing ledger column {name}"))
        };
        assert_eq!(fields[column("deck")], "B");
        assert_eq!(fields[column("kind")], "occupation");
        assert_eq!(fields[column("action")], "occupation");
        assert_eq!(fields[column("cost")], "none");
        assert_eq!(fields[column("prerequisite")], "none");
        assert_eq!(fields[column("printed_points")], "0");
        assert_eq!(fields[column("eligible_2")], "no");
        assert_eq!(fields[column("eligible_3")], "yes");
        assert_eq!(fields[column("eligible_4")], "yes");
        assert!(
            fields[column("card_text")].contains("小さい進歩を1枚出せる"),
            "the ledger card_text is the authoritative printed text"
        );
    }

    // Issue #3117 completion condition: the definition is auto-collected by
    // build.rs and registered exactly once.
    #[test]
    fn b131_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
    }

    // build.rs collects src/cards/per_card/*.rs into
    // all_per_card_definitions(), which verified_band_a_cards() chains;
    // recorded_player_exclusions() (ledger eligible_2=no) drops B131 from
    // the two-player pool only.
    #[test]
    fn b131_pool_eligibility_matches_the_ledger() {
        let two = card_set_for_game(2, true);
        assert!(
            two.definition(CARD).is_none(),
            "B131 stays out of the two-player pool"
        );
        for players in [3, 4] {
            let set = card_set_for_game(players, true);
            set.definition(CARD)
                .unwrap_or_else(|| panic!("B131 must join the {players}-player pool"));
        }
    }

    // ---------------- contract case B131-forest (accept) ----------------

    #[test]
    fn b131_wood_space_grant_offers_and_plays_a_minor() {
        let mut game = new_game(0);
        play_b131_then_seat1_filler(&mut game);
        let hand_before = game.cards.hands[0].clone();

        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("Forest placement must succeed");
        let Transition::Paused(pending) = transition else {
            panic!("B131 must pause the Forest turn with its optional grant");
        };
        assert_eq!(pending.player, 0);
        match &pending.kind {
            PendingKind::GrantedAction {
                source_card,
                action,
                trigger_space,
                optional,
            } => {
                assert_eq!(source_card, CARD);
                assert_eq!(*action, GrantedActionKind::PlayMinorImprovement);
                assert_eq!(*trigger_space, Space::Forest);
                assert!(*optional);
            }
            other => panic!("unexpected pending decision: {other:?}"),
        }
        let wood_at_pause = game.public.players[0].supply.wood;
        assert!(
            wood_at_pause >= 1,
            "the Forest pile must cover the minor's printed cost"
        );
        assert_eq!(
            game.cards.hands[0], hand_before,
            "nothing is paid before the answer"
        );
        assert!(!game
            .public
            .players[0]
            .played_cards
            .iter()
            .any(|id| id == COST_MINOR));

        let transition = game
            .resolve_pending_and_resume(PendingResolution::GrantedAction {
                detail: Some(Detail::PlayMinor {
                    card_id: COST_MINOR.to_string(),
                }),
            })
            .expect("accepting the grant must play the minor at normal cost");
        assert!(matches!(transition, Transition::Completed));
        game.validate()
            .expect("the accepted grant keeps the game valid");
        assert_eq!(
            game.public.players[0].supply.wood,
            wood_at_pause - 1,
            "the granted play pays the printed cost at normal cost"
        );
        assert!(
            !game.cards.hands[0].iter().any(|id| id == COST_MINOR),
            "the granted play moves the minor from hand to the played area"
        );
        assert!(game
            .public
            .players[0]
            .played_cards
            .iter()
            .any(|id| id == COST_MINOR));
        assert!(!game.has_pending());
    }

    // ---------------- contract case B131-declined (decline) ----------------

    #[test]
    fn b131_grant_can_be_declined() {
        let mut game = new_game(0);
        play_b131_then_seat1_filler(&mut game);
        let hand_before = game.cards.hands[0].clone();

        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("Forest placement must succeed");
        assert!(
            matches!(transition, Transition::Paused(_)),
            "B131 must pause the Forest turn with its optional grant"
        );
        let wood_at_pause = game.public.players[0].supply.wood;

        let transition = game
            .resolve_pending_and_resume(PendingResolution::GrantedAction { detail: None })
            .expect("declining the grant must resolve the turn");
        assert!(matches!(transition, Transition::Completed));
        game.validate()
            .expect("the declined grant keeps the game valid");
        assert_eq!(
            game.public.players[0].supply.wood, wood_at_pause,
            "declining pays nothing and gains nothing"
        );
        assert_eq!(
            game.cards.hands[0], hand_before,
            "the hand is untouched after the decline"
        );
        assert!(!game
            .public
            .players[0]
            .played_cards
            .iter()
            .any(|id| id == COST_MINOR));
        assert!(!game.has_pending());
    }

    // ------------- contract case B131-other-space (no trigger) -------------

    #[test]
    fn b131_grant_does_not_trigger_on_other_spaces() {
        let mut game = new_game(0);
        play_b131_then_seat1_filler(&mut game);
        let clay_before = game.public.players[0].supply.clay;

        let transition = game
            .apply_with_decisions(Action {
                space: Space::ClayPit,
                detail: Detail::None,
            })
            .expect("ClayPit placement must succeed");
        assert!(
            matches!(transition, Transition::Completed),
            "a non-wood space must not open the B131 offer"
        );
        assert!(!game.has_pending());
        assert_eq!(
            game.public.players[0].supply.clay,
            clay_before + 1,
            "the ClayPit pile is collected as usual"
        );
        assert!(game.cards.hands[0].iter().any(|id| id == COST_MINOR));
        game.validate()
            .expect("the untouched grant keeps the game valid");
    }

    // -------- contract case B131-not-minor-improvement-action (probe) --------

    /// The spec pin `counts_as_minor_improvement_action: false` (Compendium
    /// v4.1 / BGA #73640: this effect is NOT a "Minor Improvement" action)
    /// decides how every after-play hook sees B131's granted play — the same
    /// `is_improvement_action = false` gate D131's `allow_major_via_minor`
    /// reads. The probe below is an `AfterImprovementPlayedGain` (A109
    /// 小商人's effect): it fires only for the Major-or-Minor Improvement
    /// action channel, so the control pins that the probe works and the
    /// granted play must stay silent.
    #[test]
    fn b131_grant_is_not_an_improvement_action() {
        let mut game = new_game(0);
        ensure_major_improvement_revealed(&mut game);
        move_to_played(&mut game, 0, CARD);
        move_to_played(&mut game, 0, PROBE_MINOR);
        game.public.players[0].supply.set(Good::Food, 2);
        game.public.players[0].supply.set(Good::Wood, 0);
        game.public.players[0].supply.set(Good::Clay, 0);

        // Control: the identical minor through the Major or Minor Improvement
        // action fires the probe (2 - 2 food + 1 food = 1 food).
        game.apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinorChoice {
                card_id: CHOICE_MINOR.to_string(),
                option: 1,
            },
        })
        .expect("MajorImprovement + PlayMinorChoice must succeed");
        assert_eq!(
            game.public.players[0].supply.food, 1,
            "control: the action-space minor play fires the A109 gate"
        );
        assert_eq!(
            game.public.players[0].supply.wood, 1,
            "option 1 pays Wood +1"
        );
        assert_eq!(game.public.players[0].supply.clay, 0);
        assert!(game
            .public
            .players[0]
            .played_cards
            .iter()
            .any(|id| id == CHOICE_MINOR));

        game.apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .expect("seat 1 must take the free Grain Seeds turn");
        let food_before_grant = game.public.players[0].supply.food;

        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("Forest placement must succeed");
        assert!(
            matches!(transition, Transition::Paused(_)),
            "B131 must pause the Forest turn with its optional grant"
        );
        let wood_at_pause = game.public.players[0].supply.wood;

        let transition = game
            .resolve_pending_and_resume(PendingResolution::GrantedAction {
                detail: Some(Detail::PlayMinor {
                    card_id: COST_MINOR.to_string(),
                }),
            })
            .expect("accepting the B131 grant must play the minor at normal cost");
        assert!(matches!(transition, Transition::Completed));
        assert_eq!(
            game.public.players[0].supply.food, food_before_grant,
            "B131's grant is not a Minor Improvement action: the A109 gate stays silent"
        );
        assert_eq!(
            game.public.players[0].supply.wood,
            wood_at_pause - 1,
            "the granted play still pays the printed cost at normal cost"
        );
        assert!(game
            .public
            .players[0]
            .played_cards
            .iter()
            .any(|id| id == COST_MINOR));
        game.validate()
            .expect("the granted play keeps the game valid");
    }

    // ------------- one-shot headless path (no pause, auto-decline) -------------

    #[test]
    fn b131_one_shot_headless_apply_declines_the_grant() {
        let mut game = new_game(0);
        play_b131_then_seat1_filler(&mut game);
        let hand_before = game.cards.hands[0].clone();

        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("headless Forest placement must succeed");
        assert!(
            !game.has_pending(),
            "the one-shot path must not leave a decision behind"
        );
        assert_eq!(
            game.cards.hands[0], hand_before,
            "the optional grant declines on the one-shot headless path"
        );
        assert!(!game
            .public
            .players[0]
            .played_cards
            .iter()
            .any(|id| id == COST_MINOR));
        game.validate()
            .expect("the declined grant keeps the game valid");
    }

    fn new_game_with_minor(def: CardDefinition) -> Game {
        let mut set = game_set();
        let id = def.id.clone();
        set.definitions.push(def);
        let mut hands = game_hands();
        let last = hands[0].last_mut().expect("seat 0 has a hand");
        *last = id;
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 11,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("the B131 scenario game with the extra minor must set up")
    }

    #[test]
    fn b131_grant_accepts_e076_stable_return_choice() {
        let e076 = crate::cards::verified_band_e_cards()
            .into_iter()
            .find(|card| card.id == "E076")
            .expect("E076 registered");
        let mut game = new_game_with_minor(e076);
        play_b131_then_seat1_filler(&mut game);
        {
            let player = &mut game.public.players[0];
            player.farm[2].stable = true;
            player.farm[3].stable = true;
            player.farm[4].stable = true;
        }
        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("Forest placement must offer the B131 grant");
        assert!(matches!(transition, Transition::Paused(_)));
        let wood_at_pause = game.public.players[0].supply.wood;
        let transition = game
            .resolve_pending_and_resume(PendingResolution::GrantedAction {
                detail: Some(Detail::PlayMinorChoice {
                    card_id: "E076".to_string(),
                    option: 2,
                }),
            })
            .expect("B131 must accept E076's stable return choice");
        assert!(matches!(transition, Transition::Completed));
        let player = &game.public.players[0];
        assert!(player.played_cards.iter().any(|id| id == "E076"));
        assert_eq!(player.occupied_stables(), 1);
        assert_eq!(player.supply.wood, wood_at_pause + 6);
        game.validate()
            .expect("the granted E076 play keeps the game valid");
    }

    #[test]
    fn b131_grant_accepts_b041_round_space_order() {
        let b041 = crate::cards::verified_band_b_cards()
            .into_iter()
            .find(|card| card.id == "B041")
            .expect("B041 registered");
        let mut game = new_game_with_minor(b041);
        move_to_played(&mut game, 0, &occ_filler(0));
        move_to_played(&mut game, 0, &occ_filler(1));
        play_b131_then_seat1_filler(&mut game);
        game.public.players[0].supply.set(Good::Food, 5);
        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("Forest placement must offer the B131 grant");
        assert!(matches!(transition, Transition::Paused(_)));
        let transition = game
            .resolve_pending_and_resume(PendingResolution::GrantedAction {
                detail: Some(Detail::PlayMinorRoundSpaceOrder {
                    card_id: "B041".to_string(),
                    first_payload: crate::model::RoundSpacePayload::Good {
                        good: Good::Wood,
                        amount: 2,
                    },
                }),
            })
            .expect("B131 must accept B041's round-space order choice");
        assert!(matches!(transition, Transition::Completed));
        assert_eq!(game.public.players[0].supply.food, 2);
        assert!(game
            .public
            .players[0]
            .played_cards
            .iter()
            .any(|id| id == "B041"));
        game.validate()
            .expect("the granted B041 play keeps the game valid");
    }
}
