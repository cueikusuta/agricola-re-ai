// D069 小温室 (Small Greenhouse) - per-card definition (Issue #3150).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source for this card):
//   「現在のラウンドに4、7を足し、対応するラウンドスペースに野菜1ずつ置く。
//     これらのラウンドのはじめに食料1を支払ってその野菜を購入してもよい。」
// Add 4 and 7 to the current round and place 1 vegetable on each of those
// round spaces. At the beginning of those rounds, the owner may pay 1 food to
// buy that vegetable.
//
// Ledger columns (authoritative transcription): minor improvement, cost
// wood 2, prerequisite 職業1 (`CardRequirement::MinimumOccupations(1)`),
// 1 printed point. The spec data/bga-card-specs/D069.json agrees.
//
// What this file implements with existing vocabulary:
// - the cost (wood 2), the 職業1 prerequisite and the 1 printed point;
// - the placement: `OnPlayPlaceOnRoundSpaces` with `Offsets([4, 7])`, so
//   rounds past 14 are discarded by the shared resolve rules
//   (`RoundSpaceTargets::resolve`, Official Revised Rules p.6 / Appendix p.2),
//   the same shape as B044 ひな小屋.
//
// What it deliberately does NOT implement yet: the round-start purchase. The
// vegetable is not gained automatically, so this definition carries no
// `StartRoundCollectOwnRoundSpace` (that would hand out a free vegetable). The
// optional 「食料1を支払って購入」 needs a paid round-start choice, the
// `RoundSpaceAction::BuyPayload { cost }` variant that
// docs/vocab-design/future-round-deliveries.md (F8, P1-7) lists as a separate
// foundation PR. `registry::RegisteredCard::has_unwired_gameplay_effect` keeps
// D069 catalogued but out of new games' deal pool until that vocabulary
// lands, the same treatment as D027. The helper
// `d_round_and_cooking_ops::apply_small_greenhouse_purchase` already holds the
// purchase arithmetic for that future wiring.
//
// Spec: data/bga-card-specs/D069.json (review status needs_resolution).

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination, RoundSpaceTargets,
};
use crate::model::{Good, RoundSpacePayload};

/// Returns the CardDefinition for D069 小温室 (Small Greenhouse).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D069".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 2)],
        points: 1,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(1),
            },
            CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::Offsets(vec![4, 7]),
                payloads: vec![RoundSpacePayload::Good {
                    good: Good::Vegetable,
                    amount: 1,
                }],
                action: None,
                from_supply: false,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_events::dispatch_play;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, play, CardEffect, CardKind, CardRequirement,
        CardSet, PostPlayDestination, RoundSpaceTargets,
    };
    use crate::d_round_and_cooking_ops::small_greenhouse_rounds;
    use crate::model::{Good, Player, RoundSpacePayload};
    use std::collections::{BTreeMap, BTreeSet};

    /// The placement set: the printed 職業1 prerequisite is a play gate (it is
    /// checked by the play path, see `d069_play_is_refused_without_an_occupation`),
    /// so the placement tests drop that one effect and exercise the placement alone.
    fn d069_set() -> CardSet {
        let mut definition = card_definition();
        definition
            .effects
            .retain(|effect| !matches!(effect, CardEffect::Prerequisite { .. }));
        CardSet {
            definitions: vec![definition],
        }
    }

    /// Runs the on-play dispatch for `card_id` in `round` without the
    /// play-legality check (the placement is what these tests pin; cost and
    /// prerequisite are asserted on the definition itself).
    fn dispatch_d069(set: &CardSet, player: &mut Player, card_id: &str, round: u8) {
        player.played_cards.push(card_id.to_owned());
        let mut cards = crate::cards::CardState::default();
        let mut players = vec![player.clone()];
        let mut improvement_market = Vec::new();
        let mut delayed_well = BTreeMap::new();
        let used_spaces = BTreeSet::new();
        let mut event_budget = 64;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_play(
            set,
            0,
            card_id,
            0,
            &mut cards,
            &mut players,
            &mut improvement_market,
            &mut delayed_well,
            round,
            &used_spaces,
            &mut event_budget,
            &mut card_uses,
            &card_use_limits,
            &mut pending,
            false,
        )
        .expect("on-play dispatch");
        *player = players.into_iter().next().unwrap();
    }

    // Ledger row D069: minor improvement, wood 2, 職業1, 1 printed point, no
    // use limit, stays in the played area.
    #[test]
    fn d069_definition_matches_the_ledger_row() {
        let definition = card_definition();
        assert_eq!(definition.id, "D069");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 2)]);
        assert_eq!(definition.points, 1);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1),
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: RoundSpaceTargets::Offsets(vec![4, 7]),
                    payloads: vec![RoundSpacePayload::Good {
                        good: Good::Vegetable,
                        amount: 1,
                    }],
                    action: None,
                    from_supply: false,
                },
            ]
        );
        // No round-start collection: a free vegetable would contradict the
        // printed paid purchase (see the module note above).
        let has_collect = definition
            .effects
            .iter()
            .any(|effect| matches!(effect, CardEffect::StartRoundCollectOwnRoundSpace));
        assert!(!has_collect, "no automatic collection for D069");
    }

    // Issue #3150 completion condition: the definition is auto-collected by
    // build.rs and registered exactly once.
    #[test]
    fn d069_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == "D069")
                .count(),
            1
        );
    }

    // Like D027, the card stays registered but out of every dealt pool until
    // the round-start purchase vocabulary (F8) is wired.
    #[test]
    fn d069_is_registered_but_not_dealt_until_the_purchase_is_wired() {
        let registry = crate::registry::build_default_registry().expect("default registry builds");
        assert!(
            registry.get_by_external("D069").is_some(),
            "D069 is in the default registry"
        );
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition("D069").is_none(),
                "D069 would miss its purchase in a real {players}-player game yet"
            );
        }
    }

    // 「現在のラウンドに4、7を足し、対応するラウンドスペースに野菜1ずつ置く」.
    #[test]
    fn d069_places_one_vegetable_on_rounds_plus_4_and_plus_7() {
        let set = d069_set();
        let mut p = Player::new(0, 0);
        dispatch_d069(&set, &mut p, "D069", 3);

        let marked: Vec<u8> = p.round_space_deliveries.keys().copied().collect();
        assert_eq!(marked, vec![7, 10], "current+4 and current+7 are marked");
        assert_eq!(marked, small_greenhouse_rounds(3));
        for round in [7_u8, 10] {
            let entries = p.round_space_deliveries.get(&round).expect("marked round");
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].card_id, "D069");
            assert_eq!(
                entries[0].payload,
                RoundSpacePayload::Good {
                    good: Good::Vegetable,
                    amount: 1,
                }
            );
            assert!(entries[0].action.is_none());
        }
        assert_eq!(
            p.supply.get(Good::Vegetable),
            0,
            "the vegetables stay on the round spaces until bought"
        );
    }

    // Rounds above 14 are dropped: from round 10 only round 14 is marked,
    // and from round 11 nothing is marked.
    #[test]
    fn d069_drops_rounds_past_fourteen() {
        let set = d069_set();

        let mut p = Player::new(0, 0);
        dispatch_d069(&set, &mut p, "D069", 10);
        let marked: Vec<u8> = p.round_space_deliveries.keys().copied().collect();
        assert_eq!(marked, vec![14], "round 17 is beyond the game");

        let mut q = Player::new(0, 0);
        dispatch_d069(&set, &mut q, "D069", 11);
        assert!(q.round_space_deliveries.is_empty(), "15 and 18 are beyond the game");
    }

    // The printed 職業1 prerequisite is a play gate: with wood 2 in stock but no
    // occupation, the legacy play projection refuses the card (D027 pattern).
    #[test]
    fn d069_play_is_refused_without_an_occupation() {
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let mut hand = vec!["D069".to_string()];
        let mut player = Player::new(0, 0);
        player.supply.wood = 2; // enough for the printed cost
        let before = player.clone();
        let kind = CardKind::MinorImprovement;
        let played = play(&set, &mut hand, &mut player, "D069", kind, 0, 0);
        assert!(played.is_err(), "職業1 is required");
        assert_eq!(player, before);
    }
}
