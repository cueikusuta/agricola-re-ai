// A131 工芸指南 (Craft Teacher) - per-card definition (Issue #3196).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source for this card):
//   「大きい進歩の「家具製作所」か「製陶所」か「カゴ製作所」を建設するたびに、
//     職業を2枚まで職業コストなしで出せる。」
// In our own words: each time you build the major improvement Joinery
// (家具製作所), Pottery (製陶所) or Basketmaker's Workshop (カゴ製作所), you
// may play up to 2 occupations from hand without paying their occupation
// cost. Occupation, no printed card cost (the occupation cost is the Lessons
// fee, not a card cost), 0 printed points, stays in the played area, 3-4
// player games only (ledger eligible_2 = no; the same MinimumPlayers(3)
// prerequisite shape as A127 間借り人).
//
// Mechanism: the card-specific
// `CardEffect::AfterImprovementBuiltPlayFreeOccupations` rides the
// clay-construction scan (`EventKind::ClayConstruction`, the E146 転売人
// window): the scan's trigger data carries the improvement the action just
// added (found by membership against the pre-action snapshot in
// `engine::card_hooks` / the paused-chain resume), so every build route that
// appends one of the printed workshops during a work action — the Major
// Improvement space, on-play granted purchases, fireplace exchanges into the
// workshops' family — opens the offer exactly once per built workshop
// (spec `frequency: every_use`, `snapshot: after_event`,
// data/bga-card-specs/A131.json). The offer
// (`PendingKind::AfterWorkshopBuildFreeOccupations`) only opens when at
// least one hand occupation is playable at fee 0 (E115's `can_perform` gate,
// the B028 林学教育 precedent); the owner answers with 0..=2 occupation-play
// details, and each accepted play runs through the canonical
// `play_occupation_with_fee(..., fee = 0, ...)` helper (the printed
// 「職業コストなし」). Declining (or an unplayable hand) is the printed
// 「〜出せる」 and changes nothing; the headless one-shot `apply` resolves
// the offer as a decline (E115/B016/E015/B028 precedent).
//
// Sources: ledger card_text row A131 (source_url
// https://agricola.cloudfree.jp/?p=3294, checked 2026-12-04; eligibility
// basis consul_dirigens_rule, official rules
// https://shop.asmodee.ca/img/product/description/EN-AGRICOLA-CONSUL_DIRIGENS-RULES.pdf)
// and the spec JSON data/bga-card-specs/A131.json (`bga_checked`, no
// unresolved fields; test contract data/bga-card-tests/A131.json cases
// A131-normal / A131-incomplete).

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Improvement;

/// Returns the CardDefinition for A131 工芸指南 (Craft Teacher).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A131".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            },
            CardEffect::AfterImprovementBuiltPlayFreeOccupations {
                improvements: vec![
                    Improvement::Joinery,
                    Improvement::Pottery,
                    Improvement::Basketry,
                ],
                max_count: 2,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, verified_band_a_cards, CardEffect,
        CardKind, CardRequirement, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Improvement, Player, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    const CARD: &str = "A131";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A131.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A131.json"
    ));

    #[test]
    fn a131_definition_matches_ledger_spec_and_test_contract() {
        let def = card_definition();
        assert_eq!(def.id, CARD);
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.cost.is_empty(), "occupations carry no card cost");
        assert_eq!(def.points, 0);
        assert!(def.use_limit.is_none());
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            def.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::AfterImprovementBuiltPlayFreeOccupations {
                    improvements: vec![
                        Improvement::Joinery,
                        Improvement::Pottery,
                        Improvement::Basketry,
                    ],
                    max_count: 2,
                },
            ]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A131 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["name_ja"], "工芸指南");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["bga"]["eligibility"]["2"], "no");
        assert_eq!(spec["bga"]["eligibility"]["3"], "yes");
        assert_eq!(spec["bga"]["eligibility"]["4"], "yes");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert!(spec["review"]["unresolved_fields"]
            .as_array()
            .expect("unresolved_fields")
            .is_empty());
        // The effect shape: the printed workshop closed list, the free-play
        // grant capped at 2, optional, permanent, owner decides.
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_improvement");
        assert_eq!(effect["conditions"][0]["predicate"], "improvement_built_in");
        assert_eq!(
            effect["conditions"][0]["params"]["kinds"],
            serde_json::json!(["joinery", "pottery", "basketmakers_workshop"])
        );
        assert_eq!(effect["steps"][0]["operation"], "grant_action");
        assert_eq!(effect["steps"][0]["params"]["action"], "play_occupation");
        assert_eq!(effect["steps"][0]["params"]["free"], true);
        assert_eq!(effect["steps"][0]["params"]["max_count"], 2);
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["duration"], "permanent");
        assert_eq!(effect["decision_owner"], "owner");

        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("A131 contract");
        let ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(ids, vec!["A131-normal", "A131-incomplete"]);
    }

    #[test]
    fn a131_is_auto_collected_and_reachable_only_at_three_plus_players() {
        let from_per_card = all_per_card_definitions()
            .into_iter()
            .find(|card| card.id == CARD);
        assert_eq!(from_per_card.as_ref(), Some(&card_definition()));
        // The per-card definition rejoins the A band list through the
        // build.rs-collected per-card definitions appended at the end.
        assert!(verified_band_a_cards().iter().any(|card| card.id == CARD));
        assert!(card_set_for_game(2, true).definition(CARD).is_none());
        assert!(card_set_for_game(3, true).definition(CARD).is_some());
        assert!(card_set_for_game(4, true).definition(CARD).is_some());

        let raw = crate::cards::CardSet {
            definitions: vec![card_definition()],
        };
        assert!(raw.projected_for_players(2).is_err());
        assert_eq!(raw.projected_for_players(3).unwrap().definitions.len(), 1);
        assert_eq!(raw.projected_for_players(4).unwrap().definitions.len(), 1);

        let set3 = card_set_for_game(3, true);
        let player = Player::new(0, 0);
        assert!(can_play(
            &set3,
            set3.definition(CARD).unwrap(),
            &player,
            1,
            0
        ));
    }

    // ---------------- fixtures ----------------

    /// Occupations whose play never pauses or moves resources on the play
    /// itself (end-game bonuses / passives only): the free-play fixtures
    /// resolve the accepted plays without a nested decision.
    fn inert_occupations(set: &crate::cards::CardSet, needed: usize) -> Vec<String> {
        let picks: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != CARD)
            .filter(|c| {
                c.effects.iter().all(|e| {
                    matches!(
                        e,
                        CardEffect::EndGameBonus { .. }
                            | CardEffect::AllPlayerEndGameBonus { .. }
                            | CardEffect::Passive { .. }
                    )
                })
            })
            .map(|c| c.id.clone())
            .collect();
        assert!(
            picks.len() >= needed,
            "need {needed} on-play-inert occupations in the pool, found {}",
            picks.len()
        );
        picks
    }

    /// A 3-player game with explicit hands (7 occupations and 7 minors per
    /// seat, the hand-shape contract). Seat 0 leads with A131 in its played
    /// area and keeps `free_plays` on-play-inert occupations as the free-play
    /// targets. Returns the game and the two inert occupation ids.
    fn a131_game(seed: u64, free_plays: usize) -> (Game, [String; 2]) {
        let cards = card_set_for_game(3, true);
        assert!(
            cards.definition(CARD).is_some(),
            "A131 must join the 3-player pool"
        );
        let inert = inert_occupations(&cards, 2);
        let occupations: Vec<String> = cards
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != CARD)
            .map(|c| c.id.clone())
            .collect();
        let minors: Vec<String> = cards
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        assert!(
            occupations.len() >= 21 && minors.len() >= 21,
            "the pool must supply distinct hands for all three seats"
        );
        // Seat 0: A131 + the two inert free-play targets first, then fill.
        let mut hands: Vec<Vec<String>> = vec![Vec::new(), Vec::new(), Vec::new()];
        hands[0].push(inert[0].clone());
        if free_plays > 1 {
            hands[0].push(inert[1].clone());
        }
        // Collect the filler first: the lazy `filter` closure borrows
        // `hands[0]`, which the fill loop below mutates (E0502).
        let filler_pool: Vec<String> = occupations
            .iter()
            .filter(|id| !hands[0].contains(id))
            .cloned()
            .collect();
        let mut filler = filler_pool.into_iter();
        for hand in hands.iter_mut() {
            while hand.len() < 7 {
                hand.push(filler.next().expect("enough occupations"));
            }
        }
        let mut minor_iter = minors.iter().cloned();
        for hand in hands.iter_mut() {
            while hand.len() < 14 {
                hand.push(minor_iter.next().expect("enough minors"));
            }
        }

        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 3,
                seed,
                additional_action_space_enabled: false,
            },
            cards,
            hands,
            0,
        )
        .expect("game setup");
        assert_eq!(game.public.active_player, 0, "seat 0 must start");
        // A131 starts in seat 0's played area (the B025 in-play idiom): the
        // trigger tests exercise the after-build offer, not the Lessons play.
        game.cards.hands[0].retain(|id| id != CARD);
        game.cards.undealt.retain(|id| id != CARD);
        game.public.players[0].played_cards.push(CARD.to_owned());
        (game, [inert[0].clone(), inert[1].clone()])
    }

    fn buy(improvement: Improvement) -> Action {
        Action {
            space: Space::MajorImprovement,
            detail: Detail::Buy {
                improvement,
                instant_bake: 0,
            },
        }
    }

    /// The expected offer for a just-built workshop.
    fn expected_kind(source_card: &str, built: Improvement) -> PendingKind {
        PendingKind::AfterWorkshopBuildFreeOccupations {
            source_card: source_card.to_string(),
            trigger_improvement: built,
            max_count: 2,
        }
    }

    fn free_play_detail(occupation: &str) -> Detail {
        Detail::PlayOccupation {
            card_id: occupation.to_owned(),
        }
    }

    /// Seat 0 takes a neutral filler action so seat 1 becomes the actor (the
    /// non-owner test needs another seat to build).
    fn pass_to_seat_1(game: &mut Game) {
        let legal = game.legal_spaces();
        let space = [Space::DayLaborer, Space::Fishing, Space::GrainSeeds]
            .into_iter()
            .find(|space| legal.contains(space))
            .expect("neutral filler space");
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("filler placement is legal");
        assert_eq!(game.public.active_player, 1, "seat 1 acts next");
    }

    /// One neutral seat-aware filler placement (the B028 fill_one shape): no
    /// filler touches the improvement market, so the tests keep control over
    /// the builds.
    fn fill_one(game: &mut Game) {
        let legal = game.legal_spaces();
        let space = [
            Space::DayLaborer,
            Space::Fishing,
            Space::GrainSeeds,
            Space::ClayPit,
            Space::ReedBank,
        ]
        .into_iter()
        .find(|space| legal.contains(space))
        .expect("neutral filler space");
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("filler placement is legal");
    }

    /// Rounds the game over with neutral placements (the Major Improvement
    /// space is single-use per round, so the every-use test builds its second
    /// workshop in the next round; rounds 1-2 hold no harvest).
    fn advance_round(game: &mut Game) {
        let round = game.public.round;
        let mut moves = 0;
        while game.public.round == round {
            moves += 1;
            assert!(moves < 60, "filler loop did not converge");
            fill_one(game);
        }
        assert_eq!(game.public.round, round + 1);
    }

    /// Neutral placements until `target` is the actor.
    fn pass_to(game: &mut Game, target: usize) {
        let mut moves = 0;
        while game.public.active_player != target {
            moves += 1;
            assert!(moves < 60, "filler loop did not converge");
            fill_one(game);
        }
    }

    // ---------------- play path ----------------

    /// Contract A131-normal (data/bga-card-tests/A131.json): building
    /// Joinery opens the free-occupation offer, and accepting with two plays
    /// moves both occupations to the played area without paying any food.
    #[test]
    fn a131_joinery_build_opens_the_two_free_occupation_offer() {
        let (mut game, inert) = a131_game(7, 2);
        {
            let owner = &mut game.public.players[0];
            owner.supply.set(Good::Wood, 2);
            owner.supply.set(Good::Stone, 2);
            owner.supply.set(Good::Food, 3);
        }
        let food_before = game.public.players[0].supply.food;

        let transition = game
            .apply_with_decisions(buy(Improvement::Joinery))
            .unwrap();
        let pending = match transition {
            Transition::Paused(decision) => decision,
            Transition::Completed => panic!("A131 must pause with the free-play offer"),
        };
        assert_eq!(pending.player, 0, "the offer goes to the A131 owner");
        assert_eq!(
            pending.kind,
            expected_kind(CARD, Improvement::Joinery),
            "the Joinery build opened the offer"
        );
        assert!(
            game.public.players[0]
                .improvements
                .contains(&Improvement::Joinery),
            "the workshop was built before the offer"
        );
        assert!(
            !game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == &inert[0]),
            "no free play happened while the offer is open"
        );

        let done = game
            .resolve_pending_and_resume(PendingResolution::AfterWorkshopBuildFreeOccupations {
                details: vec![free_play_detail(&inert[0]), free_play_detail(&inert[1])],
            })
            .unwrap();
        assert_eq!(done, Transition::Completed);

        let owner = &game.public.players[0];
        assert!(owner.played_cards.iter().any(|id| id == &inert[0]));
        assert!(owner.played_cards.iter().any(|id| id == &inert[1]));
        assert!(
            !game.cards.hands[0].iter().any(|id| id == &inert[0]),
            "the first free play left the hand"
        );
        assert!(
            !game.cards.hands[0].iter().any(|id| id == &inert[1]),
            "the second free play left the hand"
        );
        assert_eq!(
            owner.supply.food, food_before,
            "the free plays pay no occupation cost"
        );
        assert_eq!(
            owner.supply.wood, 0,
            "only the Joinery wood was paid (2 wood)"
        );
        assert_eq!(owner.supply.stone, 0, "only the Joinery stone was paid");
        assert!(!game.has_pending(), "the action completed after resolution");
    }

    /// Contract A131-incomplete: a Fireplace build is not one of the printed
    /// workshops, so no offer opens and no free play happens
    /// (free_occupations: 0).
    #[test]
    fn a131_fireplace_build_never_opens_the_offer() {
        let (mut game, inert) = a131_game(7, 2);
        {
            let owner = &mut game.public.players[0];
            owner.supply.set(Good::Clay, 3);
        }
        let hand_before = game.cards.hands[0].clone();
        let played_before = game.public.players[0].played_cards.clone();

        let done = game
            .apply_with_decisions(buy(Improvement::Fireplace2))
            .unwrap();
        assert_eq!(done, Transition::Completed, "no decision may open");
        assert!(!game.has_pending());
        assert_eq!(game.cards.hands[0], hand_before, "the hand is untouched");
        assert_eq!(
            game.public.players[0].played_cards, played_before,
            "no free play happened"
        );
        assert!(
            game.public.players[0]
                .improvements
                .contains(&Improvement::Fireplace2),
            "the fireplace was still built"
        );
        let _ = inert;
    }

    /// The printed 「〜出せる」 can be declined: the offer opens on the
    /// Joinery build, but an empty answer plays nothing and leaves the hand
    /// and food untouched. A single-play answer is also accepted (up to 2).
    #[test]
    fn a131_declined_and_single_play_boundaries() {
        // Decline.
        let (mut game, _inert) = a131_game(7, 2);
        {
            let owner = &mut game.public.players[0];
            owner.supply.set(Good::Wood, 2);
            owner.supply.set(Good::Stone, 2);
            owner.supply.set(Good::Food, 3);
        }
        let food_before = game.public.players[0].supply.food;
        let hand_before = game.cards.hands[0].clone();
        assert!(matches!(
            game.apply_with_decisions(buy(Improvement::Joinery))
                .unwrap(),
            Transition::Paused(_)
        ));
        let done = game
            .resolve_pending_and_resume(PendingResolution::AfterWorkshopBuildFreeOccupations {
                details: Vec::new(),
            })
            .unwrap();
        assert_eq!(done, Transition::Completed);
        assert_eq!(game.cards.hands[0], hand_before, "a decline keeps the hand");
        assert_eq!(
            game.public.players[0].supply.food, food_before,
            "a decline pays no food"
        );

        // Single play: one of the two printed plays is a legal answer.
        let (mut game, inert) = a131_game(7, 2);
        {
            let owner = &mut game.public.players[0];
            owner.supply.set(Good::Clay, 2);
            owner.supply.set(Good::Stone, 2);
        }
        assert!(matches!(
            game.apply_with_decisions(buy(Improvement::Pottery))
                .unwrap(),
            Transition::Paused(_)
        ));
        let done = game
            .resolve_pending_and_resume(PendingResolution::AfterWorkshopBuildFreeOccupations {
                details: vec![free_play_detail(&inert[1])],
            })
            .unwrap();
        assert_eq!(done, Transition::Completed);
        let owner = &game.public.players[0];
        assert!(owner.played_cards.iter().any(|id| id == &inert[1]));
        assert!(!owner.played_cards.iter().any(|id| id == &inert[0]));
        assert!(
            game.cards.hands[0].iter().any(|id| id == &inert[0]),
            "only the chosen play left the hand"
        );
    }

    /// The printed 「建設するたびに」 (frequency `every_use`): after a
    /// declined offer on the first workshop, building a second printed
    /// workshop opens the offer again and accepting then works.
    #[test]
    fn a131_offer_reopens_on_the_next_workshop_build() {
        let (mut game, inert) = a131_game(7, 2);
        {
            let owner = &mut game.public.players[0];
            owner.supply.set(Good::Wood, 2);
            owner.supply.set(Good::Stone, 4);
            owner.supply.set(Good::Clay, 2);
        }

        // First build: decline.
        assert!(matches!(
            game.apply_with_decisions(buy(Improvement::Joinery))
                .unwrap(),
            Transition::Paused(_)
        ));
        game.resolve_pending_and_resume(PendingResolution::AfterWorkshopBuildFreeOccupations {
            details: Vec::new(),
        })
        .unwrap();
        assert!(!game.has_pending());

        // Second build: the Major Improvement space is single-use, so the
        // every-use repeat is exercised in the next round with seat 0 as the
        // actor again.
        advance_round(&mut game);
        pass_to(&mut game, 0);
        assert!(matches!(
            game.apply_with_decisions(buy(Improvement::Pottery))
                .unwrap(),
            Transition::Paused(_)
        ));
        let done = game
            .resolve_pending_and_resume(PendingResolution::AfterWorkshopBuildFreeOccupations {
                details: vec![free_play_detail(&inert[0])],
            })
            .unwrap();
        assert_eq!(done, Transition::Completed);
        assert!(
            game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == &inert[0]),
            "the second workshop's offer plays the occupation for free"
        );
    }

    /// Headless one-shot `apply` never pauses on the offer and never plays
    /// an occupation (E115/B016/E015/B028 precedent for the printed "may").
    #[test]
    fn a131_headless_apply_never_pauses_or_plays() {
        let (mut game, inert) = a131_game(7, 2);
        {
            let owner = &mut game.public.players[0];
            owner.supply.set(Good::Wood, 2);
            owner.supply.set(Good::Stone, 2);
        }
        let hand_before = game.cards.hands[0].clone();

        game.apply(buy(Improvement::Joinery))
            .expect("one-shot apply resolves the optional offer as a decline");
        assert!(!game.has_pending(), "no decision may stay open");
        assert_eq!(
            game.cards.hands[0], hand_before,
            "the headless decline plays nothing"
        );
        let _ = inert;
    }

    /// Another player's workshop build never opens the offer (the owner
    /// guard): only the A131 owner's own builds qualify.
    #[test]
    fn a131_non_owner_build_never_offers() {
        let (mut game, _inert) = a131_game(7, 2);
        pass_to_seat_1(&mut game);
        {
            let builder = &mut game.public.players[1];
            builder.supply.set(Good::Wood, 2);
            builder.supply.set(Good::Stone, 2);
        }
        let done = game
            .apply_with_decisions(buy(Improvement::Joinery))
            .unwrap();
        assert_eq!(done, Transition::Completed, "no decision may open");
        assert!(!game.has_pending());
        assert!(
            game.public.players[1]
                .improvements
                .contains(&Improvement::Joinery),
            "seat 1 built Joinery without any offer"
        );
        assert!(
            game.public.players[0]
                .played_cards
                .iter()
                .all(|id| id != &inert_0_of(&game)),
            "seat 0 played nothing"
        );
    }

    /// Helper for the non-owner test: seat 0's hand occupations stay put.
    fn inert_0_of(game: &Game) -> String {
        game.cards.hands[0]
            .iter()
            .find(|id| {
                game.card_set
                    .definition(id)
                    .is_some_and(|card| card.kind == CardKind::Occupation)
            })
            .cloned()
            .expect("seat 0 keeps its hand occupations")
    }
}
