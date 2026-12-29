// E103 狼 (Wolf) - per-card definition (Issue #3610).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row E103 `card_text`, the
// authoritative source named by the Issue): 「このカードの上に、下から順に
// レンガ1、木1、小麦1を重ねて置く。一番上の品物と同じ品物を得るたびに、
// その品物をこのカードからあなたのストックに移動し、猪1を得ることが
// できる。」 On play, pile 1 clay, 1 wood and 1 grain on this card from
// bottom to top. Each time the owner gains a good matching the top item,
// the owner may move that top item from the card to their supply and gain
// 1 wild boar. Cost: none, 0 printed points, no prerequisite, played area.
//
// Sources checked (own words; no rulebook PDF or card image is added):
// - Secondary/unofficial: the Agricola Revised Edition Unofficial
//   Compendium v4.1 (Scribd copy recorded in the spec) and the Agricola
//   Norge Compendium (Oddbjorn Nodland, 2024-01-01,
//   https://agricola.no/wp-content/uploads/2024/07/compendium.pdf, checked
//   2026-12-27) state the same bottom-to-top pile (1 clay, 1 wood, 1 grain)
//   and the "whenever you receive a good of the same type as the top
//   marker, you may move the marker to your supply and receive 1 wild
//   boar" reading.
// - Secondary: the third-party BGA wiki card page ?p=2650 and its English
//   card list (recorded in data/bga-card-specs/E103.json) agree with the
//   ledger text.
// No official ruling resolving the two edge cases recorded in
// docs/rule-decisions.md (whether a harvest field-phase grain gain
// triggers, and whether one simultaneous multi-good gain can chain a
// second trigger after the top is taken) was found; see the coverage
// limit below.
//
// Mechanism (existing infrastructure plus one card-specific tail offer):
// - On play, `CardEffect::CardStackLoad` loads the ordered LIFO pile into
//   `PublicState::card_stacks` via `Game::load_played_card_stacks`
//   (bottom = index 0 = clay, top = grain). The piled goods come from the
//   general supply and stay outside `Player::supply` until taken.
// - The gain trigger is a FinishPlacement tail offer in
//   `src/engine/card_hooks.rs` (`apply_post_work_card_effects`, the E053
//   shape), built by `wolf_offer` below: it compares the owner's supply
//   against the pre-action snapshot `previous` and offers the optional
//   take only when (a) E103 was already in play before the action, (b) a
//   stack entry exists, and (c) the good gained this action equals the
//   current top good. The resolution in `model/pending_resume.rs`
//   (`apply_e103_wolf_take`) pops the top token into the supply and
//   places 1 wild boar through the ordinary `place_animals` funnel.
//   The moved good is credited directly, so it never re-fires this
//   offer (no recursive trigger), and an emptied stack entry is pruned
//   so `PublicState::validate` stays satisfied.
// - Coverage limit (recorded, not a rule choice): the offer rides a work
//   action's post-work chain, offered at most once per action. Gains
//   outside a work action (harvest field phase, round-space deliveries)
//   and a second chained trigger inside one simultaneous multi-good gain
//   are the unresolved edge cases tracked in the spec; they do not open
//   the offer yet.
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`.
// Spec: data/bga-card-specs/E103.json; contract: data/bga-card-tests/E103.json.

use crate::card_stack::{get_stack, CardStackToken};
use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::{Good, Player};
use crate::pending::{PendingDecision, PendingKind};

/// The card id, shared by the definition, the engine glue and the tests.
pub const CARD_ID: &str = "E103";

/// The printed bottom-to-top pile: clay, wood, grain (grain starts on top).
pub fn pile_bottom_to_top() -> Vec<CardStackToken> {
    vec![
        CardStackToken::Good(Good::Clay),
        CardStackToken::Good(Good::Wood),
        CardStackToken::Good(Good::Grain),
    ]
}

/// Snake-case name of a good, as stored in the offer payload (the spec
/// JSON vocabulary: `clay` / `wood` / `grain`).
pub(crate) fn good_name(good: Good) -> &'static str {
    match good {
        Good::Wood => "wood",
        Good::Clay => "clay",
        Good::Reed => "reed",
        Good::Stone => "stone",
        Good::Food => "food",
        Good::Grain => "grain",
        Good::Vegetable => "vegetable",
    }
}

pub(crate) fn good_from_name(name: &str) -> Option<Good> {
    match name {
        "wood" => Some(Good::Wood),
        "clay" => Some(Good::Clay),
        "reed" => Some(Good::Reed),
        "stone" => Some(Good::Stone),
        "food" => Some(Good::Food),
        "grain" => Some(Good::Grain),
        "vegetable" => Some(Good::Vegetable),
        _ => None,
    }
}

/// The top good of this card's pile for `player`, if it is in play.
pub(crate) fn top_good(
    stacks: &crate::card_stack::CardStackRegistry,
    player: usize,
) -> Option<Good> {
    match get_stack(stacks, player, CARD_ID)?.items.last()? {
        CardStackToken::Good(good) => Some(*good),
        _ => None,
    }
}

/// E103 狼: the optional 「一番上の品物と同じ品物を得るたびに…移動し、猪1を
/// 得ることができる」 offer for one work action, or `None` when it must
/// not fire. `previous` is the owner's pre-action snapshot: the card must
/// already have been in play before the action (a card cannot answer a
/// gain made by the very action that played it), a pile must exist, and
/// the supply delta of the current top good must be positive. Goods spent
/// by the same action saturate at zero gain, matching the ledger-based
/// delta reading every other FinishPlacement snapshot hook uses.
pub(crate) fn wolf_offer(
    player: &Player,
    previous: &Player,
    stacks: &crate::card_stack::CardStackRegistry,
) -> Option<PendingDecision> {
    if !previous.played_cards.iter().any(|id| id == CARD_ID) {
        return None;
    }
    let top = top_good(stacks, player.id)?;
    let gained = player
        .supply
        .get(top)
        .saturating_sub(previous.supply.get(top));
    if gained == 0 {
        return None;
    }
    Some(PendingDecision::new(
        0,
        player.id,
        PendingKind::Custom {
            source_card: CARD_ID.to_owned(),
            payload: serde_json::json!({
                "type": "wolf_take_top",
                "good": good_name(top),
            }),
        },
        String::new(),
        serde_json::json!({"phase":"After","card_index":0,"effect_index":0}),
    ))
}

/// Returns the CardDefinition for E103 狼 (Wolf).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: CARD_ID.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::CardStackLoad {
            tokens: pile_bottom_to_top(),
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::{card_definition, good_name, pile_bottom_to_top, CARD_ID};
    use crate::card_stack::{get_stack, CardStackToken};
    use crate::cards::{
        all_per_card_definitions, card_definition as registered_definition, card_set_for_game,
        CardEffect, CardKind, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Animal, Config, Game, Good, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};
    use crate::registry::build_default_registry;

    const CARD: &str = CARD_ID;
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E103.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E103.json"
    ));

    fn stack_goods(game: &Game, player: usize) -> Vec<Good> {
        get_stack(&game.public.card_stacks, player, CARD)
            .map(|stack| {
                stack
                    .items
                    .iter()
                    .filter_map(|token| match token {
                        CardStackToken::Good(good) => Some(*good),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// 2-player game from the registered pool with E103 in seat 0's hand
    /// (7 occupations + 7 minors per seat, the A102/E123 hand shape).
    fn game_with_e103_in_hand() -> Game {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition(CARD).is_some(),
            "E103 must join the 2-player pool through the per-card chain"
        );
        let mut hands = vec![Vec::new(); 2];
        hands[0].push(CARD.to_owned());
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut deck = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != CARD);
            for (seat, hand) in hands.iter_mut().enumerate() {
                let count = if seat == 0 && kind == CardKind::Occupation {
                    6
                } else {
                    7
                };
                hand.extend(deck.by_ref().take(count).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 0xE103,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("E103 scenario game must be constructible");
        game.public.active_player = 0;
        game
    }

    /// Seat 0 has played E103 through the Lessons action, so the engine's
    /// on-play stack loader ran. Seat 0 is restored as the active player
    /// for its next work action (the E123 fixture pattern).
    fn played_game() -> Game {
        let mut game = game_with_e103_in_hand();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.to_owned(),
            },
        })
        .expect("E103 has no cost and no prerequisite");
        game.public.active_player = 0;
        game
    }

    fn assert_wolf_offer(transition: &Transition) -> serde_json::Value {
        let Transition::Paused(offer) = transition else {
            panic!("the E103 owner should be offered the top-good take");
        };
        assert_eq!(offer.player, 0);
        assert!(
            offer.is_e103_wolf_offer(),
            "unexpected pending kind {:?}",
            offer.kind
        );
        let PendingKind::Custom { payload, .. } = &offer.kind else {
            panic!("E103 offers a Custom optional decision");
        };
        payload.get("good").cloned().expect("offer good")
    }

    fn resolve_wolf(game: &mut Game, accept: bool) -> Transition {
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "accept": accept }),
        })
        .expect("resolving the E103 offer must resume")
    }

    /// E103-pile-on-play: playing piles clay, wood, grain bottom-to-top,
    /// outside the personal supply.
    #[test]
    fn e103_pile_on_play() {
        let game = played_game();
        assert_eq!(stack_goods(&game, 0), vec![Good::Clay, Good::Wood, Good::Grain]);
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.clay, 0, "piled goods are not in the supply");
        assert_eq!(owner.supply.wood, 0);
        assert_eq!(owner.supply.grain, 0);
        assert_eq!(owner.animal_count(Animal::Boar), 0);
        game.validate().unwrap();
    }

    /// E103-gain-matching-top: gaining grain (the top item) offers the
    /// optional take; accepting moves the grain to the supply and grants
    /// 1 wild boar, exposing wood as the new top.
    #[test]
    fn e103_gain_matching_top_moves_good_and_grants_boar() {
        let mut game = played_game();
        let transition = game
            .apply_with_decisions(Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            })
            .expect("Grain Seeds must be legal");
        assert_eq!(assert_wolf_offer(&transition), serde_json::json!("grain"));
        assert_eq!(game.public.players[0].supply.grain, 1, "the gain itself lands first");

        let transition = resolve_wolf(&mut game, true);
        assert!(matches!(transition, Transition::Completed));
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.grain, 2, "gained grain + moved top grain");
        assert_eq!(owner.animal_count(Animal::Boar), 1, "one wild boar granted");
        assert!(!game.has_pending());
        assert_eq!(stack_goods(&game, 0), vec![Good::Clay, Good::Wood]);
        game.validate().unwrap();
    }

    /// E103-next-top-after-move: with the grain already off the card
    /// (the contract setup state `[clay, wood]`), a wood gain matches the
    /// newly exposed wood top.
    #[test]
    fn e103_next_top_after_move() {
        let mut game = played_game();
        // Contract setup: grain already moved off, wood on top.
        let stack = crate::card_stack::get_stack_mut(&mut game.public.card_stacks, 0, CARD)
            .expect("E103 pile");
        assert_eq!(stack.pop().unwrap(), CardStackToken::Good(Good::Grain));
        assert_eq!(
            stack_goods(&game, 0),
            vec![Good::Clay, Good::Wood]
        );

        game.public.players[0].supply.wood = 0;
        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("Forest must be legal");
        assert_eq!(assert_wolf_offer(&transition), serde_json::json!("wood"));

        resolve_wolf(&mut game, true);
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.wood, 4, "3 forest wood + 1 moved top wood");
        assert_eq!(owner.animal_count(Animal::Boar), 1);
        assert_eq!(stack_goods(&game, 0), vec![Good::Clay]);
        game.validate().unwrap();
    }

    /// E103-gain-non-matching-top: gaining wood while grain is on top does
    /// not open the offer and changes nothing on the card.
    #[test]
    fn e103_gain_non_matching_top_does_not_trigger() {
        let mut game = played_game();
        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("Forest must be legal");
        assert!(matches!(transition, Transition::Completed), "no offer opens");
        let owner = &game.public.players[0];
        assert!(owner.supply.wood > 0, "the wood gain itself still lands");
        assert_eq!(owner.animal_count(Animal::Boar), 0, "no boar without a match");
        assert!(!game.has_pending());
        assert_eq!(stack_goods(&game, 0), vec![Good::Clay, Good::Wood, Good::Grain]);
        game.validate().unwrap();
    }

    /// E103-optional-decline: the printed 「〜できる」 may be declined; the
    /// pile stays unchanged and no boar is gained.
    #[test]
    fn e103_optional_decline_keeps_pile() {
        let mut game = played_game();
        let transition = game
            .apply_with_decisions(Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            })
            .expect("Grain Seeds must be legal");
        assert_eq!(assert_wolf_offer(&transition), serde_json::json!("grain"));

        resolve_wolf(&mut game, false);
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.grain, 1, "only the space gain, no moved top");
        assert_eq!(owner.animal_count(Animal::Boar), 0);
        assert!(!game.has_pending());
        assert_eq!(stack_goods(&game, 0), vec![Good::Clay, Good::Wood, Good::Grain]);
        game.validate().unwrap();
    }

    /// The one-shot `Game::apply` path resolves the printed optional with
    /// its decline default (the E053 headless precedent).
    #[test]
    fn e103_headless_apply_declines_by_default() {
        let mut game = played_game();
        game.apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .expect("Grain Seeds must be legal on the one-shot path");
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.grain, 1);
        assert_eq!(owner.animal_count(Animal::Boar), 0);
        assert!(!game.has_pending());
        assert_eq!(stack_goods(&game, 0), vec![Good::Clay, Good::Wood, Good::Grain]);
        game.validate().unwrap();
    }

    /// E103-empty-pile-no-trigger: with no goods left on the card (the
    /// stack entry is pruned once empty), a matching-type gain opens no
    /// offer.
    #[test]
    fn e103_empty_pile_no_trigger() {
        let mut game = played_game();
        crate::card_stack::remove_stack(&mut game.public.card_stacks, 0, CARD);
        let transition = game
            .apply_with_decisions(Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            })
            .expect("Grain Seeds must be legal");
        assert!(matches!(transition, Transition::Completed), "no offer on an empty pile");
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.grain, 1, "the gain itself still lands");
        assert_eq!(owner.animal_count(Animal::Boar), 0);
        assert!(!game.has_pending());
        assert!(get_stack(&game.public.card_stacks, 0, CARD).is_none());
        game.validate().unwrap();
    }

    /// Before E103 is played, gaining the would-be top good opens no
    /// offer: the trigger belongs to the played card only.
    #[test]
    fn e103_unplayed_does_not_trigger() {
        let mut game = game_with_e103_in_hand();
        let transition = game
            .apply_with_decisions(Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            })
            .expect("Grain Seeds must be legal");
        assert!(matches!(transition, Transition::Completed), "no offer while unplayed");
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.grain, 1);
        assert_eq!(owner.animal_count(Animal::Boar), 0);
        assert!(get_stack(&game.public.card_stacks, 0, CARD).is_none());
        game.validate().unwrap();
    }

    #[test]
    fn e103_definition_matches_the_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "E103 prints no play cost");
        assert_eq!(definition.points, 0, "E103 prints no points");
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::CardStackLoad {
                tokens: pile_bottom_to_top(),
            }]
        );
        assert_eq!(
            pile_bottom_to_top()
                .iter()
                .map(|token| match token {
                    CardStackToken::Good(good) => good_name(*good),
                    _ => panic!("E103 piles goods only"),
                })
                .collect::<Vec<_>>(),
            vec!["clay", "wood", "grain"]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E103 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "狼");
        assert_eq!(spec["identity"]["name_en"], "Wolf");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(
            spec["effects"][0]["steps"][0]["params"]["goods"],
            serde_json::json!(["clay", "wood", "grain"])
        );

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("E103 contract JSON");
        let case_ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec test case ids")
            .iter()
            .map(|id| id.as_str().expect("spec case id"))
            .collect();
        assert_eq!(case_ids, spec_ids);
        assert_eq!(
            case_ids,
            vec![
                "E103-pile-on-play",
                "E103-gain-matching-top",
                "E103-gain-non-matching-top",
                "E103-next-top-after-move",
                "E103-optional-decline",
                "E103-empty-pile-no-trigger",
            ]
        );
    }

    #[test]
    fn e103_is_collected_and_registered_by_the_per_card_chain() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == CARD)
            .collect();
        assert_eq!(collected, vec![card_definition()]);
        assert_eq!(
            card_set_for_game(2, true).definition(CARD),
            Some(&card_definition())
        );

        let registry = build_default_registry().expect("default registry builds");
        let card_id = registry.card_id(CARD).expect("E103 has a CardId");
        assert!(card_id.is_valid(), "E103's CardId is a valid card id");
        let card = registry.get_by_external(CARD).expect("E103 is registered");
        assert_eq!(card.to_card_definition(), card_definition());
        assert_eq!(registered_definition(CARD).as_ref(), Some(&card_definition()));
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(CARD).is_some(),
                "E103 must join the {players}-player deal pool"
            );
        }
    }
}
