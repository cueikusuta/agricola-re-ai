// E163 女パトロン (Patroness) - per-card definition (Issue #3361).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-specs/E163.json, the authoritative source;
// the same wording as the ledger row's `card_text`):
//   「このカードを出した後で職業を出すたびに、好きな建築資材1つを得る。」
// Each time after the owner plays an occupation AFTER this card, the owner
// gains one building resource (wood / clay / reed / stone) of choice.
//
// Cost: none (spec play.cost []), no prerequisite, 0 printed points.
// Timing: owner only, non-retroactive. E163 itself, occupations played before
// it and other players' occupations never fire it.
//
// Mechanism: `CardEffect::AfterOccupationChooseGain { options }`. The
// `dispatch_play` after-occupation scan that already serves C068 書棚 and
// C116 調度品職人 walks the cards played BEFORE the new occupation and opens
// the shared mandatory `PendingKind::ChooseGain` decision for the owner; the
// ordinary pending-resolution path credits exactly one chosen building
// resource. The one-shot headless path takes the first offered option (wood,
// the printed order) like E144 転売人, so seeded simulations never stall.
//
// Spec: data/bga-card-specs/E163.json. Test contract:
// data/bga-card-tests/E163.json
// (E163-after / E163-before / E163-self-play / E163-other-player).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for E163 女パトロン (Patroness).
///
/// The four printed building-resource options are carried by the effect and
/// resolved as a `ChooseGain` decision on the owner's own later occupation
/// play (see the file header). Building resources are the four the official
/// Lookout rules name (wood, clay, reed, stone), matching the spec's
/// `steps[0].params.options`.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E163".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::AfterOccupationChooseGain {
            options: vec![
                (Good::Wood, 1),
                (Good::Clay, 1),
                (Good::Reed, 1),
                (Good::Stone, 1),
            ],
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardDefinition, CardEffect, CardKind, CardSet,
        PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Space};
    use crate::pending::{GainOption, PendingKind, PendingResolution, Transition};

    const CARD: &str = "E163";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E163.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E163.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn e163_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "the occupation has no cost");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(definition.effects.len(), 1);
        let CardEffect::AfterOccupationChooseGain { options } = &definition.effects[0] else {
            panic!("E163 must carry the after-occupation choice effect");
        };
        assert_eq!(options.len(), 4, "four printed building resources");
        assert_eq!(options[0], (Good::Wood, 1));
        assert_eq!(options[1], (Good::Clay, 1));
        assert_eq!(options[2], (Good::Reed, 1));
        assert_eq!(options[3], (Good::Stone, 1));

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E163 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "女パトロン");
        assert_eq!(spec["identity"]["name_en"], "Patroness");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_occupation");
        let condition = &effect["conditions"][0];
        assert_eq!(condition["predicate"], "occupation_played_from_hand");
        assert_eq!(condition["params"]["after_this_card"], true);
        assert_eq!(condition["params"]["owner_only"], true);
        let step = &effect["steps"][0];
        assert_eq!(step["target"], "owner");
        assert_eq!(step["params"]["kind"], "choice");
        assert_eq!(step["params"]["choose"], serde_json::json!(1));
        let printed = step["params"]["options"]
            .as_array()
            .expect("the printed option list");
        assert_eq!(printed.len(), 4);
        assert_eq!(printed[0]["good"], "wood");
        assert_eq!(printed[1]["good"], "clay");
        assert_eq!(printed[2]["good"], "reed");
        assert_eq!(printed[3]["good"], "stone");
        assert_eq!(printed[0]["amount"], serde_json::json!(1));
        assert_eq!(effect["optional"], false, "the printed grant is mandatory");
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["duration"], "permanent");
        assert_eq!(effect["decision_owner"], "owner");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        assert_eq!(
            spec["review"]["test_case_ids"],
            serde_json::json!([
                "E163-after",
                "E163-before",
                "E163-self-play",
                "E163-other-player"
            ])
        );

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("E163 test contract");
        let cases = contract["cases"].as_array().expect("the contract cases");
        assert_eq!(cases.len(), 4);
        assert_eq!(cases[0]["id"], "E163-after");
        assert_eq!(cases[0]["setup"]["occupations_after_this_card"], 1);
        assert_eq!(cases[0]["action"]["choose_resource"], "stone");
        assert_eq!(
            cases[0]["expected"]["resource_delta"]["stone"],
            serde_json::json!(1)
        );
        assert_eq!(cases[1]["id"], "E163-before");
        assert_eq!(cases[1]["setup"]["occupations_before_this_card"], 1);
        assert_eq!(
            cases[1]["expected"]["resource_delta"],
            serde_json::json!({})
        );
        assert_eq!(cases[2]["id"], "E163-self-play");
        assert_eq!(cases[2]["action"]["play"], CARD);
        assert_eq!(
            cases[2]["expected"]["resource_delta"],
            serde_json::json!({})
        );
        assert_eq!(cases[3]["id"], "E163-other-player");
        assert_eq!(cases[3]["setup"]["acting_player"], "other");
        assert_eq!(
            cases[3]["expected"]["resource_delta"],
            serde_json::json!({})
        );
    }

    /// build.rs collects `src/cards/per_card/*.rs` into
    /// `all_per_card_definitions()`, the default registry chains that into the
    /// player-count independent card list, and `CardPool::new` deals every
    /// wired, non-rejected card whose eligibility allows the seat count. E163
    /// must therefore reach the ordinary game entry point at 2/3/4 players,
    /// not only the per-card collector.
    #[test]
    fn e163_is_collected_into_the_deal_pool() {
        let pooled = all_per_card_definitions()
            .into_iter()
            .find(|card| card.id == CARD)
            .expect("E163 must be defined in the per-card pool");
        assert_eq!(pooled, card_definition());
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let dealt = set
                .definition(CARD)
                .unwrap_or_else(|| panic!("{CARD} must join the {players}-player deal pool"));
            assert_eq!(dealt.kind, CardKind::Occupation);
            assert!(dealt.cost.is_empty());
            assert_eq!(dealt.points, 0);
            assert!(
                dealt.effects.iter().any(|effect| matches!(
                    effect,
                    CardEffect::AfterOccupationChooseGain { .. }
                )),
                "{CARD} must keep its after-occupation choice in the deal pool"
            );
        }
    }

    // ---------------- scenario fixtures ----------------

    fn filler(kind: CardKind, index: usize) -> String {
        match kind {
            CardKind::Occupation => format!("E163_FILLER_OCC_{index}"),
            _ => format!("E163_FILLER_MIN_{index}"),
        }
    }

    fn filler_definition(kind: CardKind, index: usize) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: filler(kind, index),
            kind,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    /// The scenario set: E163 plus effect-free filler occupations and minor
    /// improvements, seven of each per seat, which is what the setup contract
    /// (`CardState::from_hands`) requires.
    fn game_set(players: usize) -> CardSet {
        let mut definitions = vec![card_definition()];
        for index in 0..(7 * players) {
            definitions.push(filler_definition(CardKind::Occupation, index));
            definitions.push(filler_definition(CardKind::MinorImprovement, index));
        }
        let set = CardSet { definitions };
        set.validate(players)
            .expect("the E163 scenario set must be valid");
        set
    }

    /// Each seat starts with the seven occupations and seven minor
    /// improvements of the deal contract; `e163_owner` additionally holds E163
    /// in hand.
    fn game_hands(players: usize, e163_owner: Option<usize>) -> Vec<Vec<String>> {
        (0..players)
            .map(|seat| {
                let mine = e163_owner == Some(seat);
                let mut hand = Vec::new();
                if mine {
                    hand.push(CARD.to_owned());
                }
                hand.extend(
                    (seat * 7..seat * 7 + 7 - usize::from(mine))
                        .map(|index| filler(CardKind::Occupation, index)),
                );
                hand.extend(
                    (seat * 7..seat * 7 + 7)
                        .map(|index| filler(CardKind::MinorImprovement, index)),
                );
                hand
            })
            .collect()
    }

    /// A two-seat game where `first_player` starts and, when `e163_owner` is
    /// set, that seat holds E163 in hand. Both seats are funded so the
    /// occupation fee never blocks a play.
    fn new_game(first_player: usize, e163_owner: Option<usize>) -> Game {
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 163,
                additional_action_space_enabled: false,
            },
            game_set(2),
            game_hands(2, e163_owner),
            first_player,
        )
        .expect("the E163 scenario game must set up");
        for player in &mut game.public.players {
            player.supply.set(Good::Food, 5);
        }
        game
    }

    /// Move a card from its seat's hand to that seat's played area while
    /// keeping the card-zone partition (`validate_location_invariant`) exact:
    /// the card counts as played instead of being duplicated in hand and
    /// played area, so a later full validation still passes.
    fn move_to_played(game: &mut Game, seat: usize, card_id: &str) {
        if let Some(position) = game.cards.hands[seat].iter().position(|id| id == card_id) {
            game.cards.hands[seat].remove(position);
        }
        game.public.players[seat].played_cards.push(card_id.to_owned());
    }

    fn play_occupation(card_id: &str) -> Action {
        Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: card_id.to_owned(),
            },
        }
    }

    fn building_resources(game: &Game, seat: usize) -> [u32; 4] {
        let supply = &game.public.players[seat].supply;
        [supply.wood, supply.clay, supply.reed, supply.stone]
    }

    // ---------------- play path / effects ----------------

    /// Contract E163-after: playing an occupation after E163 opens the
    /// four-way building-resource choice for the owner, and the chosen
    /// resource is credited by the ordinary resolution path.
    #[test]
    fn e163_after_occupation_grants_the_chosen_building_resource() {
        let mut game = new_game(0, Some(0));
        move_to_played(&mut game, 0, CARD);
        let before = building_resources(&game, 0);
        let later = filler(CardKind::Occupation, 0);

        let transition = game
            .apply_with_decisions(play_occupation(&later))
            .expect("the later occupation play must resolve");
        let Transition::Paused(decision) = transition else {
            panic!("E163 must open the building-resource choice");
        };
        assert_eq!(decision.player, 0, "the choice belongs to the owner");
        let PendingKind::ChooseGain {
            source_card,
            options,
        } = &decision.kind
        else {
            panic!("E163 must use the shared ChooseGain decision");
        };
        assert_eq!(source_card, CARD);
        let offered: Vec<(Good, u32)> = options.iter().map(|o| (o.good, o.amount)).collect();
        assert_eq!(offered.len(), 4);
        assert_eq!(offered[0], (Good::Wood, 1));
        assert_eq!(offered[1], (Good::Clay, 1));
        assert_eq!(offered[2], (Good::Reed, 1));
        assert_eq!(offered[3], (Good::Stone, 1));

        game.resolve_pending_and_resume(PendingResolution::ChooseGain {
            chosen: GainOption {
                good: Good::Stone,
                amount: 1,
            },
        })
        .expect("the chosen building resource must resolve");
        let after = building_resources(&game, 0);
        assert_eq!(
            after,
            [before[0], before[1], before[2], before[3] + 1],
            "the chosen stone must be credited to the owner"
        );
        assert!(!game.has_pending(), "the choice is complete");
    }

    /// Contract E163-before: occupations played before this card never grant
    /// anything retroactively.
    #[test]
    fn e163_occupation_played_before_this_card_does_not_trigger() {
        let mut game = new_game(0, Some(0));
        move_to_played(&mut game, 0, &filler(CardKind::Occupation, 0));
        let before = building_resources(&game, 0);

        let transition = game
            .apply_with_decisions(play_occupation(CARD))
            .expect("playing E163 must resolve");
        assert!(
            matches!(transition, Transition::Completed),
            "an occupation played before E163 must not open a decision"
        );
        assert!(!game.has_pending());
        assert_eq!(building_resources(&game, 0), before);
    }

    /// Contract E163-self-play: playing E163 itself does not fire its own
    /// after-this-card effect.
    #[test]
    fn e163_own_play_does_not_trigger() {
        let mut game = new_game(0, Some(0));
        let before = building_resources(&game, 0);

        let transition = game
            .apply_with_decisions(play_occupation(CARD))
            .expect("playing E163 must resolve");
        assert!(
            matches!(transition, Transition::Completed),
            "E163 must not trigger on its own play"
        );
        assert!(!game.has_pending());
        assert_eq!(building_resources(&game, 0), before);
    }

    /// Contract E163-other-player: another player's occupation play never
    /// fires the owner's E163.
    #[test]
    fn e163_other_players_occupation_does_not_trigger() {
        // Seat 1 starts, so the first occupation play belongs to them while
        // seat 0 already owns E163.
        let mut game = new_game(1, Some(0));
        move_to_played(&mut game, 0, CARD);
        let before = building_resources(&game, 0);
        let later = filler(CardKind::Occupation, 7);

        let transition = game
            .apply_with_decisions(play_occupation(&later))
            .expect("the other player's occupation play must resolve");
        assert!(
            matches!(transition, Transition::Completed),
            "another player's occupation must not open the owner's decision"
        );
        assert!(!game.has_pending());
        assert_eq!(building_resources(&game, 0), before);
    }
}
