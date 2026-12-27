// C016 畑の柵 (Field Fences) - per-card definition (Issue #3329).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PassiveRule, PostPlayDestination};
use crate::engine::{build_pastures_with_plan_on_space, can_fence_with_field_discount, Detail};
use crate::model::{Good, Player, Space};
use crate::pending::{PendingDecision, PendingKind};
use crate::turn_flow_ops::GrantedActionKind;

/// Returns the CardDefinition for C016 畑の柵 (Field Fences).
///
/// Minor improvement, cost 2 food, no prerequisite, 0 printed points
/// (ledger row C016, data/bga-card-specs/C016.json). Printed body (ledger
/// `card_text`, cross-checked against the BGA wiki page ?p=3073): the owner
/// may immediately take one Build Fences action, and during that action
/// fence segments bordering a field tile cost no wood.
///
/// The optional action (「行ってもよい」; `effects[0].optional` corrected
/// in docs/rule-decisions.md) uses the existing `GrantedAction` decision at
/// `ChainStep::AfterCardPlay`. The passive flag scopes the discount to that
/// decision: accepting builds through the ordinary fencing path; declining
/// clears it, so a later fencing action cannot inherit the discount.
/// Spec: data/bga-card-specs/C016.json.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C016".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 2)],
        points: 0,
        effects: vec![CardEffect::Passive {
            rule: PassiveRule::FreeFieldFencesOnce,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// Shared post-play scans call this for both the initial play and continuation
/// after another card decision. The passive arms the discount; the decision
/// scopes it to this immediate action and gives the owner the printed decline.
pub(crate) fn post_play_offer(
    card: &CardDefinition,
    owner: &mut Player,
    space: Space,
    card_index: usize,
    effect_index: usize,
) -> Option<PendingDecision> {
    if card.id != "C016"
        || !owner.free_field_fences_once
        || !matches!(
            card.effects.get(effect_index),
            Some(CardEffect::Passive {
                rule: PassiveRule::FreeFieldFencesOnce,
            })
        )
    {
        return None;
    }
    if !can_fence_with_field_discount(owner) {
        owner.free_field_fences_once = false;
        return None;
    }
    Some(PendingDecision::new(
        0,
        owner.id,
        PendingKind::GrantedAction {
            source_card: card.id.clone(),
            action: GrantedActionKind::BuildFences,
            trigger_space: space,
            optional: true,
        },
        String::new(),
        serde_json::json!({"card_index":card_index,"effect_index":effect_index,"phase":"After"}),
    ))
}

/// A reservation (including E152) bypasses the post-work scan. Only a
/// newly armed discount belongs to the minor played by this reservation.
pub(crate) fn reserved_offer(
    set: &crate::cards::CardSet,
    before: &Player,
    owner: &mut Player,
) -> Option<PendingDecision> {
    if !owner.free_field_fences_once || before.free_field_fences_once {
        return None;
    }
    let card = set.definition("C016")?;
    let index = owner.played_cards.iter().position(|id| id == "C016")?;
    post_play_offer(card, owner, Space::MajorImprovement, index, 0)
}

pub(crate) fn is_fencing_detail(detail: &Detail) -> bool {
    match detail {
        Detail::Fence { .. } | Detail::FenceDetailed { .. } => true,
        Detail::WithCostSubstitution { detail, .. } => matches!(
            detail.as_ref(),
            Detail::Fence { .. } | Detail::FenceDetailed { .. }
        ),
        _ => false,
    }
}

/// An explicit decline expires the discount. Accepted fencing uses the normal
/// builder (including occupancy, the 15-piece limit and substitutions); failed
/// plans leave the discount and the pending decision available for retry.
pub(crate) fn resolve_fences(owner: &mut Player, detail: Option<&Detail>) -> Result<(), String> {
    if !owner.free_field_fences_once || !owner.played_cards.iter().any(|id| id == "C016") {
        return Err("C016 fencing offer is no longer active".into());
    }
    let Some(detail) = detail else {
        owner.free_field_fences_once = false;
        return Ok(());
    };
    let (regions, occupancy, substitution) = match detail {
        Detail::Fence { pastures } => (pastures, None, None),
        Detail::FenceDetailed {
            pastures,
            occupancy,
        } => (pastures, Some(occupancy.as_slice()), None),
        Detail::WithCostSubstitution { detail, plan } => match detail.as_ref() {
            Detail::Fence { pastures } => (pastures, None, Some(plan)),
            Detail::FenceDetailed {
                pastures,
                occupancy,
            } => (pastures, Some(occupancy.as_slice()), Some(plan)),
            _ => return Err("C016 resolution must be a Build Fences detail".into()),
        },
        _ => return Err("C016 resolution must be a Build Fences detail".into()),
    };
    build_pastures_with_plan_on_space(
        owner,
        regions,
        occupancy,
        substitution,
        Some(Space::Fencing),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, play, verified_band_c_cards,
        verified_basic_card_set, CardSet,
    };
    use crate::engine::{build_pastures_with_plan, Action};
    use crate::model::{Config, Game, RoundCard, Tile};
    use crate::pending::{PendingResolution, Transition};

    fn c016_set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    fn drafted_game() -> Game {
        let set = card_set_for_game(2, true);
        let mut occupations: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation)
            .map(|card| card.id.clone())
            .collect();
        occupations.sort();
        occupations.dedup();
        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "C016")
            .map(|card| card.id.clone())
            .collect();
        minors.sort();
        minors.dedup();
        assert!(occupations.len() >= 14 && minors.len() >= 13);
        let mut first = vec!["C016".to_owned()];
        first.extend(occupations.iter().take(7).cloned());
        first.extend(minors.iter().take(6).cloned());
        let mut second: Vec<String> = occupations.iter().skip(7).take(7).cloned().collect();
        second.extend(minors.iter().skip(6).take(7).cloned());
        let hands = vec![first, second];
        (1..=128)
            .find_map(|seed| {
                let game = Game::with_cards_and_hands_with_start_player(
                    Config {
                        players: 2,
                        seed,
                        additional_action_space_enabled: false,
                    },
                    set.clone(),
                    hands.clone(),
                    0,
                )
                .expect("C016 test setup");
                game.public
                    .revealed
                    .contains(&RoundCard::Fencing)
                    .then_some(game)
            })
            .expect("Fencing is revealed in round one for a test seed")
    }

    fn game_with_c016_in_hand(wood: u32) -> Game {
        let mut game = drafted_game();
        let player = &mut game.public.players[0];
        player.supply.food = 5;
        player.supply.wood = wood;
        player.farm[12].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        game
    }

    fn play_action() -> Action {
        Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C016".to_owned(),
            },
        }
    }

    fn assert_offer(game: &Game) {
        let pending = game
            .pending()
            .expect("C016 must pause immediately after play");
        assert_eq!(pending.player, 0);
        assert!(matches!(
            &pending.kind,
            PendingKind::GrantedAction {
                source_card,
                action: GrantedActionKind::BuildFences,
                trigger_space: Space::MeetingPlace,
                optional: true,
            } if source_card == "C016"
        ));
        assert_eq!(pending.context["card_index"], 0);
        assert_eq!(pending.context["effect_index"], 0);
        assert_eq!(pending.context["phase"], "After");
        assert!(matches!(
            &pending.continuation,
            crate::pending::Continuation::PostWork { .. }
        ));
    }

    /// Plays C016 through the canonical legacy `cards::play` path (the same
    /// path the presets passive test activated the inline definition
    /// through): pays the cost, applies the passive, moves the card to the
    /// played area.
    fn play_c016(player: &mut Player) -> Result<(), String> {
        let set = c016_set();
        let mut hand = vec!["C016".to_string()];
        play(
            &set,
            &mut hand,
            player,
            "C016",
            CardKind::MinorImprovement,
            1,
            0,
        )
    }

    #[test]
    fn c016_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, "C016");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Food, 2)]);
        assert_eq!(definition.points, 0);
        assert_eq!(
            definition.effects,
            vec![CardEffect::Passive {
                rule: PassiveRule::FreeFieldFencesOnce,
            }]
        );
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
    }

    #[test]
    fn c016_is_collected_by_the_generated_per_card_registration() {
        // build.rs collects src/cards/per_card/*.rs automatically; the card
        // must be collected exactly once and reach the default registry and
        // the full game catalog through verified_band_c_cards' C chain.
        let collected: Vec<CardDefinition> = all_per_card_definitions()
            .into_iter()
            .filter(|card| card.id == "C016")
            .collect();
        assert_eq!(collected, vec![card_definition()]);
        assert!(verified_band_c_cards().iter().any(|card| card.id == "C016"));
        assert!(card_set_for_game(2, true).definition("C016").is_some());
        // C-deck cards stay out of the built-in A/B two-player preset.
        let preset = verified_basic_card_set(2).expect("two-player base set");
        assert!(preset.definition("C016").is_none());
    }

    /// The definition must mirror the printed body recorded in
    /// `data/bga-card-specs/C016.json`: 2-food cost, no prerequisite, 0
    /// points, played-area destination, and the optional immediate
    /// Build Fences step with free field-adjacent segments. The optional
    /// flag follows docs/rule-decisions.md (Compendium v4.1 / BGA wiki
    /// ?p=3073 corrected `effects[0]` from forced to optional) and the
    /// ledger card_text 「行ってもよい」.
    #[test]
    fn c016_spec_json_matches_printed_body() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let spec_path = root.join("data").join("bga-card-specs").join("C016.json");
        let text = std::fs::read_to_string(&spec_path).expect("read C016 spec JSON");
        let spec: serde_json::Value = serde_json::from_str(&text).expect("C016 spec is valid JSON");
        assert_eq!(spec["card_id"], "C016");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "畑の柵");
        assert_eq!(spec["play"]["cost"][0]["good"], "food");
        assert_eq!(spec["play"]["cost"][0]["amount"], 2);
        assert_eq!(
            spec["play"]["prerequisites"].as_array().map(Vec::len),
            Some(0)
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effects = spec["effects"].as_array().expect("spec carries effects");
        assert_eq!(effects.len(), 1);
        assert_eq!(effects[0]["optional"], true);
        assert_eq!(effects[0]["decision_owner"], "owner");
        let params = &effects[0]["steps"][0]["params"];
        assert_eq!(params["kind"], "build_fences_now");
        assert_eq!(params["free_fences_adjacent_to_fields"], true);

        // The test contract carries the normal / zero-adjacent / cost cases
        // this file's behavior tests below pin at the engine level.
        let contract_path = root.join("data").join("bga-card-tests").join("C016.json");
        let text = std::fs::read_to_string(&contract_path).expect("read C016 test contract");
        let contract: serde_json::Value =
            serde_json::from_str(&text).expect("C016 contract is valid JSON");
        let case_ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract carries cases")
            .iter()
            .filter_map(|case| case["id"].as_str())
            .collect();
        assert_eq!(
            case_ids,
            vec!["C016-normal", "C016-zero-adjacent", "C016-cost"]
        );
    }

    /// Contract C016-cost: playing pays exactly 2 food, arms the one-shot
    /// field-fence discount, and the card stays in the played area for its
    /// printed 0 points.
    #[test]
    fn c016_play_pays_two_food_and_arms_the_discount() {
        let mut player = Player::new(0, 0);
        player.supply.food = 5;
        play_c016(&mut player).expect("C016 play should succeed with 2 food");
        assert_eq!(player.supply.food, 3, "food_delta -2 (C016-cost)");
        assert!(player.free_field_fences_once, "the one-shot flag is armed");
        assert_eq!(player.played_cards, vec!["C016".to_string()]);
        assert_eq!(player.card_points, 0, "printed points are 0");
    }

    #[test]
    fn c016_cannot_be_played_without_two_food() {
        let mut player = Player::new(0, 0);
        player.supply.food = 1;
        assert!(play_c016(&mut player).is_err());
        assert_eq!(player.supply.food, 1, "nothing is paid on a failed play");
        assert!(!player.free_field_fences_once);
        assert!(player.played_cards.is_empty());
    }

    /// Contract C016-normal at the engine level: with a field tile at cell
    /// 12, fencing cells 13/14 builds 6 segments, the segment bordering the
    /// field is free, so 5 wood is paid; the flag is consumed, and a second
    /// fencing action (cells 7/8, with cell 7 bordering field 12 and cell 8
    /// touching the existing pasture at 13) pays full price for all 5 new
    /// segments; the shared edge with pasture 13 already exists.
    #[test]
    fn c016_field_adjacent_fences_are_free_once() {
        let mut player = Player::new(0, 0);
        player.supply.food = 2;
        player.supply.wood = 20;
        player.farm[12].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        play_c016(&mut player).expect("C016 play should succeed");
        assert!(player.free_field_fences_once);

        build_pastures_with_plan(&mut player, &[vec![13, 14]], None, None)
            .expect("fencing 13/14 should succeed");
        assert_eq!(
            player.supply.wood, 15,
            "6 segments, the field-bordering one free: wood_delta -5"
        );
        assert_eq!(player.fences.len(), 6);
        assert!(!player.free_field_fences_once, "flag is consumed");

        build_pastures_with_plan(&mut player, &[vec![7, 8]], None, None)
            .expect("fencing 7/8 should succeed next to pasture 13");
        assert_eq!(
            player.supply.wood, 10,
            "one-shot: the second fencing pays for all 5 new segments"
        );
        assert_eq!(player.fences.len(), 11);
    }

    /// Contract C016-zero-adjacent: with no field tile on the farm, the
    /// armed discount saves nothing — every segment costs its normal wood —
    /// and the flag is still consumed by that fencing action.
    #[test]
    fn c016_zero_adjacent_fences_all_cost_wood() {
        let mut player = Player::new(0, 0);
        player.supply.food = 2;
        player.supply.wood = 20;
        play_c016(&mut player).expect("C016 play should succeed");

        build_pastures_with_plan(&mut player, &[vec![13, 14]], None, None)
            .expect("fencing 13/14 should succeed");
        assert_eq!(
            player.supply.wood, 14,
            "no field-adjacent segment: all 6 segments paid"
        );
        assert_eq!(player.fences.len(), 6);
        assert!(!player.free_field_fences_once, "flag is consumed");
    }

    #[test]
    fn c016_failed_fencing_preserves_the_discount_and_player() {
        let mut player = Player::new(0, 0);
        player.supply.food = 2;
        player.supply.wood = 4;
        player.farm[12].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        play_c016(&mut player).expect("C016 play should succeed");
        let before = player.clone();
        assert!(build_pastures_with_plan(&mut player, &[vec![13, 14]], None, None).is_err());
        assert_eq!(
            player, before,
            "a failed plan cannot spend wood or consume C016"
        );
        player.supply.wood = 5;
        build_pastures_with_plan(&mut player, &[vec![13, 14]], None, None)
            .expect("retry with five wood should succeed");
        assert_eq!(player.supply.wood, 0);
        assert!(!player.free_field_fences_once);
    }

    #[test]
    fn c016_live_play_offers_an_immediate_choice_and_replays_the_build() {
        let mut game = drafted_game();
        let config = game.config.clone();
        let cards = game.card_set.as_ref().clone();
        let hands = game.cards.hands.clone();
        for space in [
            Space::Forest,
            Space::DayLaborer,
            Space::GrainSeeds,
            Space::Fishing,
            Space::Forest,
            Space::ReedBank,
        ] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .expect("work before C016");
        }
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.players[0].supply.wood, 6);
        assert!(matches!(
            game.apply_with_decisions(play_action()).expect("C016 play"),
            Transition::Paused(_)
        ));
        assert_offer(&game);
        assert!(game.public.players[0].free_field_fences_once);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "C016"));
        assert!(game.public.players[0].fences.is_empty());
        let hash = game.state_hash();
        assert!(game
            .resolve_pending_and_resume(PendingResolution::GrantedAction {
                detail: Some(Detail::Fence {
                    pastures: vec![vec![0]]
                }),
            })
            .is_err());
        assert_eq!(
            game.state_hash(),
            hash,
            "invalid fencing must preserve the decision"
        );
        assert_offer(&game);
        assert!(game
            .resolve_pending_and_resume(PendingResolution::GrantedAction {
                detail: Some(Detail::Fence { pastures: vec![] }),
            })
            .is_err());
        assert_eq!(
            game.state_hash(),
            hash,
            "empty fencing must preserve the decision"
        );
        assert!(game
            .resolve_pending_and_resume(PendingResolution::GrantedAction {
                detail: Some(Detail::None),
            })
            .is_err());
        assert_eq!(
            game.state_hash(),
            hash,
            "wrong detail must preserve the decision"
        );
        assert_eq!(
            game.resolve_pending_and_resume(PendingResolution::GrantedAction {
                detail: Some(Detail::Fence {
                    pastures: vec![vec![13, 14]]
                }),
            })
            .expect("valid fencing decision"),
            Transition::Completed
        );
        assert_eq!(game.public.players[0].supply.wood, 0);
        assert_eq!(game.public.players[0].fences.len(), 6);
        assert!(!game.public.players[0].free_field_fences_once);
        assert!(!game.has_pending());
        assert_eq!(game.public.active_player, 1);
        let replay = Game::replay_with_setup_and_start_player(
            config,
            cards,
            Some(hands),
            Some(0),
            &game.log.events,
        )
        .expect("C016 live play and fencing replay");
        assert_eq!(replay.public, game.public);
        assert_eq!(replay.state_hash(), game.state_hash());
    }

    #[test]
    fn c016_decline_expires_before_the_next_fencing_action() {
        let mut game = game_with_c016_in_hand(20);
        assert!(matches!(
            game.apply_with_decisions(play_action()).unwrap(),
            Transition::Paused(_)
        ));
        assert_offer(&game);
        assert_eq!(
            game.resolve_pending_and_resume(PendingResolution::GrantedAction { detail: None })
                .expect("explicit decline"),
            Transition::Completed
        );
        assert!(!game.public.players[0].free_field_fences_once);
        assert!(game.public.players[0].fences.is_empty());
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("opponent work");
        assert_eq!(game.public.active_player, 0);
        game.apply(Action {
            space: Space::Fencing,
            detail: Detail::Fence {
                pastures: vec![vec![13, 14]],
            },
        })
        .expect("ordinary fencing after decline");
        assert_eq!(
            game.public.players[0].supply.wood, 14,
            "all 6 edges cost wood"
        );
        assert_eq!(game.public.players[0].fences.len(), 6);
        assert!(!game.public.players[0].free_field_fences_once);
    }

    #[test]
    fn c016_field_edge_makes_three_wood_payable_but_unavailable_fencing_expires() {
        let mut game = game_with_c016_in_hand(3);
        assert!(matches!(
            game.apply_with_decisions(play_action()).unwrap(),
            Transition::Paused(_)
        ));
        assert_offer(&game);
        assert_eq!(game.public.players[0].supply.wood, 3);
        game.resolve_pending_and_resume(PendingResolution::GrantedAction {
            detail: Some(Detail::Fence {
                pastures: vec![vec![13]],
            }),
        })
        .expect("three paid edges plus the field edge");
        assert_eq!(game.public.players[0].supply.wood, 0);
        assert_eq!(game.public.players[0].fences.len(), 4);
        assert!(!game.public.players[0].free_field_fences_once);

        let mut game = drafted_game();
        game.public.players[0].supply.wood = 3;
        assert_eq!(
            game.apply_with_decisions(play_action()).unwrap(),
            Transition::Completed
        );
        assert!(!game.has_pending());
        assert!(!game.public.players[0].free_field_fences_once);
        assert!(game.public.players[0].fences.is_empty());
        assert_eq!(game.public.players[0].supply.wood, 3);
    }

    #[test]
    fn c016_all_field_adjacent_edges_can_be_built_without_wood() {
        let mut game = game_with_c016_in_hand(0);
        // The four neighboring fields must themselves form one connected
        // region: 2-1-6-11-12-13-8, without using the proposed pasture at 7.
        for cell in [1, 2, 6, 8, 11, 13] {
            game.public.players[0].farm[cell].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        assert!(matches!(
            game.apply_with_decisions(play_action()).unwrap(),
            Transition::Paused(_)
        ));
        assert_offer(&game);
        assert!(game
            .fence_hints()
            .proposals
            .iter()
            .any(|proposal| { proposal.pastures == vec![vec![7]] && proposal.cost_wood == 0 }));
        game.resolve_pending_and_resume(PendingResolution::GrantedAction {
            detail: Some(Detail::Fence {
                pastures: vec![vec![7]],
            }),
        })
        .expect("all four adjacent edges are free");
        assert_eq!(game.public.players[0].supply.wood, 0);
        assert_eq!(game.public.players[0].fences.len(), 4);
        assert!(!game.public.players[0].free_field_fences_once);
    }

    #[test]
    fn c016_offers_the_free_thirteenth_fence_when_only_a_split_fits() {
        let mut owner = Player::new(0, 0);
        owner.supply.wood = 12;
        owner.supply.food = 2;
        for cell in &mut owner.farm[6..=9] {
            cell.tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        let row = vec![10, 11, 12, 13, 14];
        build_pastures_with_plan(&mut owner, &[row], None, None).unwrap();
        assert_eq!(owner.fences.len(), 12);
        assert_eq!(owner.supply.wood, 0);
        play_c016(&mut owner).unwrap();
        assert!(!can_fence_with_field_discount(&owner));
        owner.played_cards.push("C088".into());
        let card = card_definition();
        let offer = post_play_offer(&card, &mut owner, Space::MeetingPlace, 0, 0);
        assert!(offer.is_some());
        let proposal = Game::fence_hints_for_payer(&owner)
            .proposals
            .into_iter()
            .find(|p| p.kind == "split" && p.cost_wood == 0)
            .expect("C088 pays for the split");
        let detail = Detail::FenceDetailed {
            pastures: proposal.pastures,
            occupancy: proposal.occupancy.unwrap(),
        };
        resolve_fences(&mut owner, Some(&detail)).unwrap();
        assert_eq!(owner.fences.len(), 13);
        assert_eq!(owner.pastures.len(), 2);
        assert_eq!(owner.supply.wood, 0);
        assert!(!owner.free_field_fences_once);
    }

    #[test]
    fn c016_headless_play_declines_without_leaking_the_discount() {
        let mut game = game_with_c016_in_hand(20);
        game.apply(play_action()).expect("headless C016 play");
        assert!(!game.has_pending());
        assert!(!game.public.players[0].free_field_fences_once);
        assert!(game.public.players[0].fences.is_empty());
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "C016"));
    }
}
