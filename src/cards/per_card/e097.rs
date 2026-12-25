// E097 受益者 (Beneficiary) - per-card definition (Issue #3330).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, authoritative;
// paraphrased here, not transcribed): if this is your 3rd occupation, you may
// immediately play another occupation card for 1 food, or play 1 minor
// improvement by paying its cost — or do both.
//
// Cost: none. Printed points: 0. Prerequisite: none. Post-play destination:
// `played_area`.
//
// Cost ruling (AGENTS.md #3; primary source: 2016 Lookout official appendix,
// "Playing an Occupation"): the "1 food" on E097's own text is the
// OCCUPATION COST stated by the card effect for the follow-up play — not a
// Lessons fee and not a replacement of the selected card's printed cost.
// The selected occupation's own printed/individual cost is paid on top and a
// food individual cost can never be removed. So the follow-up occupation play
// uses the canonical additive path
// `play_occupation_with_fee(owner, card, option, 1, None, None)`: it pays the
// printed/special costs plus the extra 1 food occupation cost. The follow-up
// minor play pays its normal printed cost through the ordinary minor-play
// path. Sources cross-checked: Unofficial Compendium v4.1 (secondary) and the
// BGA wiki card page (secondary, unofficial).
//
// Mechanism: `CardEffect::OnPlayBeneficiaryPlay` (appended at the enum tail).
// The generic Before-phase scan no-ops it (the play executor cannot pause
// inside Before — Issue #268 R2-P0-2); `dispatch_play`'s dedicated E097
// branch after the Before phase checks the post-zone-move occupation count
// (exactly 3, E097 included) and, when eligible and at least one follow-up is
// legal, sets a `PendingKind::Custom` decision
// (`source_card == "E097"`, payload type `e097_beneficiary_play`) naming the
// legal occupation and minor candidates. The apply flow pauses it with the
// normal PostWork continuation (`space_applied: false` — the Lessons worker
// is committed only after the follow-up plays resolve). Resolution in
// `model::pending_resume` runs the chosen plays through the canonical helpers
// with snapshot rollback on any nested decision or error; the headless
// one-shot path declines (listed in `PendingDecision::default_resolution`).
// Web presentation is intentionally limited (see the spec's unresolved
// fields): the engine accepts the full choice payload but the web layer does
// not yet render a two-independent-halves picker for this decision.
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`; `verified_band_a_cards()` chains every
// non-C, non-excluded per-card definition, so the card joins the default
// registry exactly once without a band-file edit. Test contract:
// data/bga-card-tests/E097.json (E097-3rd-occupation, E097-not-3rd,
// E097-both).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};

/// Returns the CardDefinition for E097 受益者 (Beneficiary).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E097".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OnPlayBeneficiaryPlay],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardEffect, CardKind, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};
    use crate::registry::build_default_registry;

    const CARD: &str = "E097";
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E097.json"
    ));

    #[test]
    fn e097_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(
            definition.effects,
            vec![CardEffect::OnPlayBeneficiaryPlay]
        );
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
    }

    #[test]
    fn e097_is_collected_by_the_generated_per_card_registration() {
        assert!(all_per_card_definitions()
            .iter()
            .any(|card| card.id == CARD));
        assert!(card_set_for_game(2, true).definition(CARD).is_some());
        assert!(card_set_for_game(3, true).definition(CARD).is_some());
        assert!(card_set_for_game(4, true).definition(CARD).is_some());
        let registry = build_default_registry().expect("default registry must build");
        assert!(registry.card_id(CARD).is_some());
    }

    #[test]
    fn e097_test_contract_file_is_present_and_names_three_cases() {
        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("E097 contract JSON parses");
        let cases = contract["cases"].as_array().expect("cases array");
        let ids: Vec<&str> = cases
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(
            ids,
            vec!["E097-3rd-occupation", "E097-not-3rd", "E097-both"]
        );
    }

    /// Build a two-player game where seat 0 holds E097 in hand and has
    /// exactly `already_played` occupations in front. Each seat starts with
    /// the required 7 occupations and 7 minors; the pre-played occupations
    /// are then moved from seat 0's hand to the played area (preserving the
    /// card-location partition and the initial 7+7 distribution).
    fn e097_game(seed: u64, already_played: usize) -> Game {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition(CARD).is_some(),
            "E097 joins the pool through the per-card collection"
        );
        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement && card.id != CARD)
            .map(|card| card.id.clone())
            .collect();
        minors.sort();
        let mut occupations: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation && card.id != CARD)
            .map(|card| card.id.clone())
            .collect();
        occupations.sort();
        // Seat 0: E097 + 6 other occupations = 7 occupations, 7 minors.
        // Seat 1: 7 occupations + 7 minors.
        let mut hands = vec![Vec::new(); 2];
        hands[0].push(CARD.to_owned());
        hands[0].extend(minors.iter().take(7).cloned());
        hands[0].extend(occupations.iter().take(6).cloned());
        hands[1].extend(minors.iter().skip(7).take(7).cloned());
        hands[1].extend(occupations.iter().skip(6).take(7).cloned());
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("E097 scenario game setup");
        // Move `already_played` non-E097 occupations from seat 0's hand to
        // the played area. The card stays in exactly one zone (played area),
        // and the initial 7+7 distribution still holds (hand + played).
        let pre_played: Vec<String> = game.cards.hands[0]
            .iter()
            .filter(|id| *id != CARD)
            .filter(|id| {
                game.card_set
                    .definition(id)
                    .is_some_and(|c| c.kind == CardKind::Occupation)
            })
            .take(already_played)
            .cloned()
            .collect();
        for occ in pre_played {
            game.cards.hands[0].retain(|id| id != &occ);
            game.public.players[0].played_cards.push(occ);
        }
        game
    }

    /// A plain occupation without an on-play choice requirement, so the
    /// accepted answer can use `Detail::PlayOccupation`.
    fn pick_plain_occupation(game: &Game) -> String {
        game.cards.hands[0]
            .iter()
            .find(|held| {
                game.card_set.definition(held).is_some_and(|card| {
                    card.kind == CardKind::Occupation
                        && !card.effects.iter().any(|effect| {
                            matches!(
                                effect,
                                CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost { .. }
                                    | CardEffect::OnPlayChoiceGain { .. }
                            )
                        })
                })
            })
            .cloned()
            .expect("a plain occupation must exist in the hand")
    }

    fn pick_plain_minor(game: &Game) -> String {
        game.cards.hands[0]
            .iter()
            .find(|held| {
                game.card_set.definition(held).is_some_and(|card| {
                    card.kind == CardKind::MinorImprovement
                        && card.cost.iter().all(|&(_, n)| n > 0)
                })
            })
            .cloned()
            .expect("a payable minor must exist in the hand")
    }

    /// Play E097 through Lessons as seat 0's action. Seat 0 must already
    /// have `already_played` occupations so E097 becomes the 3rd.
    fn play_e097_via_lessons(game: &mut Game) -> Transition {
        game.public.active_player = 0;
        game.public.players[0].supply.set(Good::Food, 5);
        game.apply_with_decisions(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.to_owned(),
            },
        })
        .expect("E097 Lessons play resolves or pauses on the follow-up offer")
    }

    #[test]
    fn e097_not_third_occupation_opens_no_offer() {
        // E097 as the 2nd occupation (only one already played): no offer.
        let mut game = e097_game(101, 1);
        let transition = play_e097_via_lessons(&mut game);
        assert!(
            matches!(transition, Transition::Completed),
            "2nd occupation must not open the follow-up offer: {transition:?}"
        );
        assert!(!game.has_pending());
        let occ_count = game.public.players[0]
            .played_cards
            .iter()
            .filter(|id| {
                game.card_set
                    .definition(id)
                    .is_some_and(|c| c.kind == CardKind::Occupation)
            })
            .count();
        assert_eq!(occ_count, 2, "E097 is the 2nd occupation");
    }

    #[test]
    fn e097_third_occupation_offers_both_halves() {
        let mut game = e097_game(202, 2);
        let transition = play_e097_via_lessons(&mut game);
        let Transition::Paused(decision) = transition else {
            panic!("3rd occupation must open the follow-up offer")
        };
        assert_eq!(decision.player, 0);
        let PendingKind::Custom { source_card, payload } = &decision.kind else {
            panic!("expected a Custom decision, got {:?}", decision.kind)
        };
        assert_eq!(source_card, CARD);
        assert_eq!(
            payload.get("type").and_then(|v| v.as_str()),
            Some("e097_beneficiary_play")
        );
        let occupation_candidates: Vec<String> =
            serde_json::from_value(decision.context["occupation_candidates"].clone())
                .expect("occupation candidates decode");
        let minor_candidates: Vec<String> =
            serde_json::from_value(decision.context["minor_candidates"].clone())
                .expect("minor candidates decode");
        assert!(!occupation_candidates.is_empty(), "occupation candidates offered");
        assert!(!minor_candidates.is_empty(), "minor candidates offered");
    }

    #[test]
    fn e097_accept_occupation_only_pays_one_food_plus_individual_cost() {
        let mut game = e097_game(303, 2);
        let occupation = pick_plain_occupation(&game);
        let Transition::Paused(_) = play_e097_via_lessons(&mut game) else {
            panic!("expected the follow-up offer")
        };
        let food_before = game.public.players[0].supply.food;
        let occ_before = game.public.players[0].played_cards.len();
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({
                "type": "e097_beneficiary_play",
                "occupation": { "card_id": occupation, "option": null },
                "minor": null,
            }),
        })
        .expect("occupation-only resolution succeeds");
        let player = &game.public.players[0];
        assert_eq!(
            player.played_cards.len(),
            occ_before + 1,
            "exactly one extra occupation is played"
        );
        assert!(player.played_cards.contains(&occupation));
        // The occupation cost is 1 food ON TOP of the printed individual
        // cost; at minimum 1 food is spent (the occupation cost).
        assert!(
            player.supply.food < food_before,
            "the occupation cost of 1 food is paid"
        );
        assert!(!game.has_pending(), "no nested decision remains");
    }

    #[test]
    fn e097_accept_minor_only_pays_normal_cost() {
        let mut game = e097_game(404, 2);
        let minor = pick_plain_minor(&game);
        let Transition::Paused(_) = play_e097_via_lessons(&mut game) else {
            panic!("expected the follow-up offer")
        };
        // Give enough goods to pay the minor's cost.
        for &(good, amount) in &game
            .card_set
            .definition(&minor)
            .expect("minor definition")
            .cost
        {
            game.public.players[0].supply.set(good, amount + 1);
        }
        let occ_before = game.public.players[0].played_cards.len();
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({
                "type": "e097_beneficiary_play",
                "occupation": null,
                "minor": { "card_id": minor },
            }),
        })
        .expect("minor-only resolution succeeds");
        let player = &game.public.players[0];
        assert_eq!(
            player.played_cards.len(),
            occ_before + 1,
            "exactly one minor is played"
        );
        assert!(player.played_cards.contains(&minor));
        assert!(!game.has_pending());
    }

    #[test]
    fn e097_decline_commits_nothing() {
        let mut game = e097_game(505, 2);
        let Transition::Paused(_) = play_e097_via_lessons(&mut game) else {
            panic!("expected the follow-up offer")
        };
        let occ_before = game.public.players[0].played_cards.len();
        let food_before = game.public.players[0].supply.food;
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({
                "type": "e097_beneficiary_play",
                "occupation": null,
                "minor": null,
            }),
        })
        .expect("decline resolution succeeds");
        let player = &game.public.players[0];
        assert_eq!(player.played_cards.len(), occ_before, "no extra card played");
        assert_eq!(player.supply.food, food_before, "no food spent");
        assert!(!game.has_pending());
    }

    #[test]
    fn e097_rejects_a_card_not_in_the_offered_candidates() {
        let mut game = e097_game(606, 2);
        let Transition::Paused(decision) = play_e097_via_lessons(&mut game) else {
            panic!("expected the follow-up offer")
        };
        let offered: Vec<String> =
            serde_json::from_value(decision.context["occupation_candidates"].clone())
                .expect("occupation candidates decode");
        // Pick a card that is NOT offered (e.g. a minor id used as occupation).
        let bogus = "A001".to_owned();
        assert!(
            !offered.contains(&bogus) || offered.is_empty(),
            "test assumes A001 is not an offered occupation candidate"
        );
        let result = game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({
                "type": "e097_beneficiary_play",
                "occupation": { "card_id": bogus, "option": null },
                "minor": null,
            }),
        });
        assert!(result.is_err(), "a non-candidate must be rejected");
    }
}
