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

    /// Build an isolated two-player game with E097 and zero-effect filler
    /// cards. The set has exactly the 14 occupations and 14 minors needed for
    /// two full hands; moving filler occupations to the played area preserves
    /// both the card-location partition and the initial 7+7 distribution.
    fn e097_game(seed: u64, already_played: usize) -> Game {
        assert!(already_played <= 6);
        let mut definitions = vec![card_definition()];
        let mut seat0_hand = vec![CARD.to_owned()];
        let mut seat1_hand = Vec::new();
        for i in 0..14 {
            let id = format!("E097_M_{i}");
            // The first minor has a known normal cost; the others are free.
            let cost = if i == 0 {
                vec![(Good::Food, 1)]
            } else {
                vec![]
            };
            definitions.push(crate::cards::CardDefinition {
                use_limit: None,
                id: id.clone(),
                kind: CardKind::MinorImprovement,
                cost,
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            });
            if i < 7 {
                seat0_hand.push(id);
            } else {
                seat1_hand.push(id);
            }
        }
        for i in 0..13 {
            let id = format!("E097_O_{i}");
            // O_2 has a printed individual food cost, distinguishing it from
            // the additional 1-food occupation cost granted by E097.
            let cost = if i == 2 {
                vec![(Good::Food, 2)]
            } else {
                vec![]
            };
            definitions.push(crate::cards::CardDefinition {
                use_limit: None,
                id: id.clone(),
                kind: CardKind::Occupation,
                cost,
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            });
            if i < 6 {
                seat0_hand.push(id);
            } else {
                seat1_hand.push(id);
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed,
                additional_action_space_enabled: false,
            },
            crate::cards::CardSet { definitions },
            vec![seat0_hand, seat1_hand],
            0,
        )
        .expect("E097 scenario game setup");
        for i in 0..already_played {
            let occ = format!("E097_O_{i}");
            let index = game.cards.hands[0]
                .iter()
                .position(|id| id == &occ)
                .expect("pre-played occupation starts in seat 0's hand");
            game.cards.hands[0].remove(index);
            game.public.players[0].played_cards.push(occ);
        }
        game.cards
            .validate_in_game(&game.card_set, &game.public.players)
            .expect("E097 fixture preserves the card-location partition and scores");
        game.cards
            .validate_initial_distribution(&game.card_set, &game.public.players)
            .expect("E097 fixture preserves the initial 7+7 distribution");
        game
    }

    fn offered_candidates(game: &Game, key: &str) -> Vec<String> {
        let pending = game.pending.as_ref().expect("E097 offer must be paused");
        serde_json::from_value(pending.context[key].clone()).expect("candidate list decodes")
    }

    /// Pick a simple offered occupation, preferring the one with a printed
    /// individual food cost so the additive-cost assertion is meaningful.
    fn pick_offered_occupation(game: &Game) -> String {
        let candidates = offered_candidates(game, "occupation_candidates");
        candidates
            .iter()
            .find(|id| {
                game.card_set.definition(id).is_some_and(|card| {
                    card.effects.is_empty()
                        && card.cost.iter().any(|&(good, amount)| {
                            good == Good::Food && amount > 0
                        })
                })
            })
            .cloned()
            .expect("the offered occupation with a printed food cost must exist")
    }

    /// Pick a simple offered minor with a known food cost.
    fn pick_offered_minor(game: &Game) -> String {
        let candidates = offered_candidates(game, "minor_candidates");
        candidates
            .iter()
            .find(|id| {
                game.card_set.definition(id).is_some_and(|card| {
                    card.effects.is_empty()
                        && card.cost.iter().any(|&(good, amount)| {
                            good == Good::Food && amount > 0
                        })
                })
            })
            .cloned()
            .expect("the offered minor with a printed food cost must exist")
    }

    fn food_cost(game: &Game, card_id: &str) -> u32 {
        game.card_set
            .definition(card_id)
            .expect("chosen card definition")
            .cost
            .iter()
            .map(|(good, amount)| {
                if *good == Good::Food {
                    *amount
                } else {
                    0
                }
            })
            .sum()
    }

    /// Play E097 through Lessons as seat 0's action. Seat 0 must already
    /// have `already_played` occupations so E097 becomes the 3rd.
    fn play_e097_via_lessons(game: &mut Game) -> Transition {
        game.public.active_player = 0;
        // Fund every good before the action so the paused decision's state
        // hash remains valid when the test resolves it.
        for good in [
            Good::Wood,
            Good::Clay,
            Good::Reed,
            Good::Stone,
            Good::Food,
            Good::Grain,
            Good::Vegetable,
        ] {
            game.public.players[0].supply.set(good, 10);
        }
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
        let Transition::Paused(_) = play_e097_via_lessons(&mut game) else {
            panic!("expected the follow-up offer")
        };
        let occupation = pick_offered_occupation(&game);
        let individual_cost = food_cost(&game, &occupation);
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
        assert_eq!(
            player.supply.food,
            food_before - 1 - individual_cost,
            "the 1-food occupation cost is added to the printed individual cost"
        );
        assert!(!game.has_pending(), "no nested decision remains");
    }

    #[test]
    fn e097_accept_minor_only_pays_normal_cost() {
        let mut game = e097_game(404, 2);
        let Transition::Paused(_) = play_e097_via_lessons(&mut game) else {
            panic!("expected the follow-up offer")
        };
        let minor = pick_offered_minor(&game);
        let normal_cost = food_cost(&game, &minor);
        let food_before = game.public.players[0].supply.food;
        let cards_before = game.public.players[0].played_cards.len();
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
            cards_before + 1,
            "exactly one minor is played"
        );
        assert!(player.played_cards.contains(&minor));
        assert_eq!(
            player.supply.food,
            food_before - normal_cost,
            "the minor pays its normal printed cost"
        );
        assert!(!game.has_pending());
    }

    #[test]
    fn e097_accept_both_halves_plays_both_cards() {
        let mut game = e097_game(454, 2);
        let Transition::Paused(_) = play_e097_via_lessons(&mut game) else {
            panic!("expected the follow-up offer")
        };
        let occupation = pick_offered_occupation(&game);
        let minor = pick_offered_minor(&game);
        let occupation_cost = 1 + food_cost(&game, &occupation);
        let minor_cost = food_cost(&game, &minor);
        let food_before = game.public.players[0].supply.food;
        let cards_before = game.public.players[0].played_cards.len();
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({
                "type": "e097_beneficiary_play",
                "occupation": { "card_id": occupation, "option": null },
                "minor": { "card_id": minor },
            }),
        })
        .expect("both follow-up plays resolve");
        let player = &game.public.players[0];
        assert_eq!(player.played_cards.len(), cards_before + 2);
        assert!(player.played_cards.contains(&occupation));
        assert!(player.played_cards.contains(&minor));
        assert_eq!(
            player.supply.food,
            food_before - occupation_cost - minor_cost,
            "both independent halves pay their own costs"
        );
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

    #[test]
    fn e097_granted_chapel_registers_and_can_be_used_by_other_player() {
        use crate::cards::{card_set_for_game, CardKind};
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Space};
        use crate::pending::{PendingKind, PendingResolution, Transition};

        let mut set=card_set_for_game(2,true);
        // Chapel is an explicitly selected held card in this fixture; do
        // not infer its presence from the normal random-deal registry.
        if set.definition("A039").is_none() {
            set.definitions.push(crate::cards::per_card_generated::a039::card_definition());
        }
        let named=["A104","A105","E097","A039"];
        set.definitions.sort_by_key(|card| !named.contains(&card.id.as_str()));
        let mut hands=vec![Vec::new();2];
        for kind in [CardKind::Occupation,CardKind::MinorImprovement] {
            let mut pool=set.definitions.iter().filter(|card|card.kind==kind);
            for hand in &mut hands {
                hand.extend(pool.by_ref().take(7).map(|card|card.id.clone()));
            }
        }
        let mut game=Game::with_cards_and_hands_with_start_player(
            Config {players:2,seed:3600,additional_action_space_enabled:true},
            set,hands,0).unwrap();
        for (space,detail) in [
            (Space::Lessons,Detail::PlayOccupation {card_id:"A104".into()}),
            (Space::GrainSeeds,Detail::None),
            (Space::Forest,Detail::None),
            (Space::Fishing,Detail::None),
            (Space::Lessons,Detail::PlayOccupation {card_id:"A105".into()}),
            (Space::Fishing,Detail::None),
            (Space::ClayPit,Detail::None),
            (Space::ReedBank,Detail::None),
        ] {
            game.apply(Action {space,detail}).unwrap();
        }
        assert_eq!(game.public.round,3);
        let step=game.apply_with_decisions(Action {space:Space::Lessons,
            detail:Detail::PlayOccupation {card_id:"E097".into()}}).unwrap();
        assert!(matches!(&step,Transition::Paused(p)
            if matches!(&p.kind,PendingKind::Custom {source_card,..} if source_card=="E097")));
        let before=game.public.players[0].supply.clone();
        assert!(game.cards.hands[0].contains(&"A039".to_owned()));
        assert!(before.wood>=3 && before.clay>=2);
        assert!(game.pending().unwrap().context["minor_candidates"]
            .as_array().unwrap().contains(&serde_json::json!("A039")));
        game.resolve_pending_and_resume(PendingResolution::Custom {payload:serde_json::json!({
            "type":"e097_beneficiary_play","occupation":null,"minor":{"card_id":"A039"}
        })}).unwrap();
        assert!(game.public.players[0].played_cards.contains(&"A039".to_owned()));
        assert_eq!(game.public.players[0].supply.wood,before.wood-3);
        assert_eq!(game.public.players[0].supply.clay,before.clay-2);
        assert_eq!(game.public.card_action_spaces.get("A039").unwrap().owner_seat,0);
        assert_eq!(game.public.active_player,1);
        assert!(game.legal_spaces().contains(&Space::Chapel));
        let grain=game.public.players[0].supply.grain;
        let other_grain=game.public.players[1].supply.grain;
        let points=game.public.players[1].bonus_points;
        game.apply(Action {space:Space::Chapel,detail:Detail::None}).unwrap();
        assert_eq!(game.public.players[0].supply.grain,grain+1);
        assert_eq!(game.public.players[1].supply.grain,other_grain-1);
        assert_eq!(game.public.players[1].bonus_points,points+3);
        assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public,game.public);
    }

}
