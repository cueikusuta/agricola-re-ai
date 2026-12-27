// A073 農業用肥料 (Agricultural Fertilizers) - per-card definition (Issue #2849, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};

/// Returns the CardDefinition for A073 農業用肥料 (Agricultural Fertilizers).
///
/// Minor improvement, no cost, 0 printed points, prerequisite at least 1
/// pasture (ledger `data/bga-card-base-ledger.csv` row A073; printed body:
/// 「アクション1回で未使用の農場スペース2以上を使用済みにするたびに、
/// 追加で「種をまく」アクションを得る。」).
///
/// Each time ONE of the owner's own worker actions converts at least 2
/// previously-unused farmyard spaces into used ones, the owner gains one
/// additional Sow action — once per qualifying action, never once per
/// converted space (`frequency: every_use`). The conversion is judged per
/// action from the pre-action player snapshot the after-worker dispatcher
/// threads (`PhaseTriggerData::previous_player`, the A068/E140 pattern)
/// with the same used/unused boundary the engine already applies to A040
/// 陶工の中庭's clay collection (`engine::take_clay_from_cells` runs at the
/// plow / fence / room-build / stable-on-empty sites): a cell is unused
/// while it holds neither a tile nor a stable, and used once either
/// appears, so plowing, fencing, room and stable building all feed the
/// same predicate.
///
/// The granted action rides the shared `PendingKind::GrantedAction` sow
/// decision (the E115 種の下僕 executor), so a granted sow fires the
/// after-sow triggers exactly like the ordinary sow space and can never
/// disagree with it. The grant itself is automatic (spec
/// `optional: false`, `decision_owner: none`); taking the offered sow
/// stays the owner's choice as with every granted action, so the decision
/// carries `optional: true` and the one-shot headless path resolves
/// without pausing (E115/B016 precedent).
///
/// Spec: data/bga-card-specs/A073.json, test contract:
/// data/bga-card-tests/A073.json.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A073".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::PastureCount(1),
            },
            CardEffect::AfterWorkerGrantSowIfFarmyardSpacesConverted { min_spaces: 2 },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        can_play, card_set_for_game, CardEffect, CardKind, CardRequirement, PostPlayDestination,
    };
    use crate::engine::{Action, Detail, Plant};
    use crate::model::{Config, Crop, Game, Pasture, Player, RoundCard, Space, Tile};
    use crate::pending::{PendingKind, PendingResolution, Transition};
    use crate::turn_flow_ops::GrantedActionKind;

    const CARD: &str = "A073";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A073.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A073.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn a073_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "A073");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert!(definition.cost.is_empty(), "the printed card has no cost");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::Prerequisite {
                rule: CardRequirement::PastureCount(1),
            }, CardEffect::AfterWorkerGrantSowIfFarmyardSpacesConverted { min_spaces: 2 }] => {}
            other => panic!("unexpected A073 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A073 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "農業用肥料");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(
            spec["play"]["prerequisites"],
            serde_json::json!([{ "predicate": "pasture_count", "params": { "n": 1 } }])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_worker_space");
        assert_eq!(
            effect["conditions"][0]["predicate"],
            "farmyard_unused_became_used"
        );
        assert_eq!(effect["conditions"][0]["params"]["n"], 2);
        assert_eq!(effect["steps"][0]["operation"], "grant_action");
        assert_eq!(effect["steps"][0]["target"], "owner");
        assert_eq!(effect["steps"][0]["params"]["action"], "sow");
        assert_eq!(effect["optional"], false);
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["snapshot"], "after_event");
        assert_eq!(effect["decision_owner"], "none");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("A073 contract");
        let cases: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(
            cases,
            vec!["A073-normal", "A073-not-triggered", "A073-boundary"]
        );
    }

    #[test]
    fn a073_is_collected_into_the_game_card_set() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains:
        // the registered game set must therefore contain A073 at every count.
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("A073 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
        }
    }

    // ---------------- play path ----------------

    /// 牧場1 prerequisite: the play is refused while the owner keeps no
    /// fenced pasture and allowed once one exists (ledger prerequisite
    /// 牧場1; the staged empty plowed field beside it does not count).
    #[test]
    fn a073_requires_a_pasture_to_play() {
        let set = card_set_for_game(2, true);
        let def = set.definition(CARD).expect("A073 in the 2-player pool");
        let mut player = Player::new(0, 0);
        player.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        assert!(
            !can_play(&set, def, &player, 5, 0),
            "a player with no pasture must refuse the play"
        );
        player.farm[3].tile = Tile::Pasture { id: 1 };
        player.pastures.push(Pasture {
            id: 1,
            cells: vec![3],
            animal: None,
            quantity: 0,
        });
        assert!(
            can_play(&set, def, &player, 5, 0),
            "one fenced pasture must allow the play"
        );
    }

    /// A 2-player game from the full catalog with A073 already in seat 0's
    /// played area and seat 0 to move (contract `card_played: true`; the
    /// printed play has no cost and no on-play decision, so the effect-only
    /// fixture stages it directly). Fencing is swapped into the revealed
    /// round card so the fence actions below are legal at round 1, keeping
    /// `revealed.len() == round` and the round-deck union intact the same
    /// way the B094 follow-up fixture (a071) does.
    fn game_with_a073_played() -> Game {
        let cards = card_set_for_game(2, true);
        assert!(
            cards.definition(CARD).is_some(),
            "A073 must join the 2-player pool"
        );
        let mut hands = vec![Vec::new(), Vec::new()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut source = cards
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != CARD);
            for hand in hands.iter_mut() {
                hand.extend(source.by_ref().take(7).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            cards,
            hands,
            0,
        )
        .expect("game setup");
        assert_eq!(game.public.active_player, 0, "seat 0 must start");
        game.public.players[0].played_cards.push(CARD.to_owned());
        if !game.public.revealed.contains(&RoundCard::Fencing) {
            if let Some(pos) = game
                .hidden_round_deck
                .iter()
                .position(|card| *card == RoundCard::Fencing)
            {
                let displaced = game.public.revealed[0];
                game.public.revealed[0] = RoundCard::Fencing;
                game.hidden_round_deck[pos] = displaced;
            }
        }
        game
    }

    /// Stage seat 0 with an empty plowed field (cell 2) and 1 grain so the
    /// granted Sow is performable, plus `wood`/`reed` for the build.
    fn stage_sow_and_building(game: &mut Game, wood: u32, reed: u32) {
        let player = &mut game.public.players[0];
        player.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        player.supply.grain = 1;
        player.supply.wood = wood;
        player.supply.reed = reed;
    }

    fn sow_acceptance() -> PendingResolution {
        PendingResolution::GrantedAction {
            detail: Some(Detail::Sow {
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            }),
        }
    }

    /// Asserts the transition paused on A073's granted Sow decision for the
    /// given trigger space.
    fn expect_sow_grant(transition: Transition, expected_space: Space) {
        match transition {
            Transition::Paused(decision) => {
                assert_eq!(decision.player, 0);
                match decision.kind {
                    PendingKind::GrantedAction {
                        source_card,
                        action,
                        trigger_space,
                        optional,
                    } => {
                        assert_eq!(source_card, CARD);
                        assert_eq!(action, GrantedActionKind::Sow);
                        assert_eq!(trigger_space, expected_space);
                        assert!(optional, "taking the offered sow stays a choice");
                    }
                    other => panic!("unexpected pending kind: {other:?}"),
                }
            }
            Transition::Completed => panic!("A073 must pause with the granted Sow"),
        }
    }

    /// Contract A073-normal: one fencing action enclosing 3 previously
    /// unused farmyard spaces pauses with exactly ONE granted Sow; taking
    /// it sows the staged empty field, declining changes nothing.
    #[test]
    fn a073_fencing_three_spaces_grants_one_optional_sow() {
        let mut game = game_with_a073_played();
        stage_sow_and_building(&mut game, 12, 0);
        let transition = game
            .apply_with_decisions(Action {
                space: Space::Fencing,
                detail: Detail::Fence {
                    pastures: vec![vec![6, 7, 8]],
                },
            })
            .expect("3-cell fence placement");
        expect_sow_grant(transition, Space::Fencing);
        // The pasture itself resolved before the grant paused.
        for cell in [6, 7, 8] {
            assert!(matches!(
                game.public.players[0].farm[cell].tile,
                Tile::Pasture { .. }
            ));
        }

        // Declining the optional grant leaves the board unchanged.
        let mut declined = game.clone();
        assert_eq!(
            declined
                .resolve_pending_and_resume(PendingResolution::GrantedAction { detail: None })
                .expect("declined granted sow"),
            Transition::Completed
        );
        assert_eq!(
            declined.public.players[0].farm[2].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        );
        assert_eq!(declined.public.players[0].supply.grain, 1);

        // Accepting sows the staged field through the canonical sow path
        // (the standard 3-grain stack, the supply grain consumed).
        let mut accepted = game.clone();
        assert_eq!(
            accepted
                .resolve_pending_and_resume(sow_acceptance())
                .expect("accepted granted sow"),
            Transition::Completed
        );
        assert!(!accepted.has_pending(), "no further decision may follow");
        assert_eq!(
            accepted.public.players[0].farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3,
            }
        );
        assert_eq!(accepted.public.players[0].supply.grain, 0);
    }

    /// Contract A073-not-triggered: an action that converts only ONE unused
    /// farmyard space (a one-cell pasture, and separately a single plow)
    /// grants nothing, with the sow itself fully performable.
    #[test]
    fn a073_single_conversion_does_not_trigger() {
        let mut game = game_with_a073_played();
        stage_sow_and_building(&mut game, 8, 0);
        let transition = game
            .apply_with_decisions(Action {
                space: Space::Fencing,
                detail: Detail::Fence {
                    pastures: vec![vec![9]],
                },
            })
            .expect("1-cell fence placement");
        assert_eq!(transition, Transition::Completed);
        assert!(!game.has_pending(), "one converted space grants nothing");
        assert!(matches!(
            game.public.players[0].farm[9].tile,
            Tile::Pasture { .. }
        ));

        // Keep the same board and a legal sow available across both actions.
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("other player's turn");
        assert_eq!(game.public.active_player, 0);
        let transition = game
            .apply_with_decisions(Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 1 },
            })
            .expect("single plow placement");
        assert_eq!(transition, Transition::Completed);
        assert!(!game.has_pending(), "one plowed field grants nothing");
        assert_eq!(
            game.public.players[0].farm[1].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        );
    }

    #[test]
    fn a073_non_owner_build_does_not_grant_sow_to_either_seat() {
        let mut game = game_with_a073_played();
        stage_sow_and_building(&mut game, 12, 5);
        game.public.players[0].played_cards.clear();
        game.public.players[1].played_cards.push(CARD.to_owned());
        game.public.players[1].farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        game.public.players[1].supply.grain = 1;
        let transition = game
            .apply_with_decisions(Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![1, 6],
                    stables: vec![],
                },
            })
            .expect("two-room build");
        assert_eq!(transition, Transition::Completed);
        assert!(!game.has_pending());
        assert_eq!(game.public.players[0].supply.grain, 1);
        assert_eq!(game.public.players[1].supply.grain, 1);
    }

    /// Contract A073-boundary: a two-room build converts exactly 2 unused
    /// farmyard spaces and the qualifying action grants exactly one Sow —
    /// one decision, and no second grant after it resolves.
    #[test]
    fn a073_two_room_build_grants_exactly_one_sow() {
        let mut game = game_with_a073_played();
        stage_sow_and_building(&mut game, 12, 5);
        let transition = game
            .apply_with_decisions(Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![1, 6],
                    stables: vec![],
                },
            })
            .expect("two-room build");
        expect_sow_grant(transition, Space::FarmExpansion);
        assert_eq!(game.public.players[0].rooms(), 4, "two rooms built");
        let mut accepted = game;
        assert_eq!(
            accepted
                .resolve_pending_and_resume(sow_acceptance())
                .expect("accepted granted sow"),
            Transition::Completed
        );
        assert!(
            !accepted.has_pending(),
            "no second decision may follow the granted sow"
        );
    }

    /// The headless one-shot apply cannot represent the pause, so the
    /// E115/B016 precedent resolves the automatic grant without a decision
    /// instead of stalling the trajectory.
    #[test]
    fn a073_headless_apply_resolves_without_pausing() {
        let mut game = game_with_a073_played();
        stage_sow_and_building(&mut game, 12, 5);
        game.apply(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![1, 6],
                stables: vec![],
            },
        })
        .expect("two-room build");
        assert!(!game.has_pending(), "headless path never stalls");
        assert_eq!(game.public.players[0].rooms(), 4);
        assert_eq!(
            game.public.players[0].farm[2].tile,
            Tile::Field {
                crop: None,
                remaining: 0,
            },
            "the granted sow is not auto-taken"
        );
    }

    /// The granted Sow is offered only when it is currently performable
    /// (an empty plowed field plus a crop in supply, the E115 gate): with
    /// nothing to sow the qualifying action resolves without a decision.
    #[test]
    fn a073_grant_is_not_offered_when_sowing_is_not_performable() {
        let mut game = game_with_a073_played();
        // Two-room staging WITHOUT the empty plowed field or a crop.
        let player = &mut game.public.players[0];
        player.supply.wood = 12;
        player.supply.reed = 5;
        let transition = game
            .apply_with_decisions(Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![1, 6],
                    stables: vec![],
                },
            })
            .expect("two-room build");
        assert_eq!(transition, Transition::Completed);
        assert!(!game.has_pending(), "no sowable state means no offer");
        assert_eq!(game.public.players[0].rooms(), 4);
    }
}
