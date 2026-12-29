// A131 工芸指南 (Craft Teacher) - per-card definition (Issue #3197).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source for this card):
//   「大きい進歩の「家具製作所」か「製陶所」か「カゴ製作所」を建設するたびに、
//     職業を2枚まで職業コストなしで出せる。」
// Each time after you build Joinery, Pottery, or Basketmaker's Workshop, you
// can play up to 2 occupations without paying an occupation cost.
//
// Cost: none (ledger play cost `none`, spec play.cost []), 0 printed points.
// Eligibility: 3+ players only (ledger eligible_2=no; spec bga.eligibility
// 2=no / 3=yes / 4=yes), ban_status strong. The 2p ineligibility is encoded
// as the leading `Prerequisite { MinimumPlayers(3) }` effect (the A127
// 間借り人 shape), so the registry review eligibility, the standard deal pool
// and the game-entry projection all reject 2-player games.
//
// Mechanism: the major-improvement purchase dispatch
// (`EventKind::ClayConstruction` with the bought improvement — the C115
// 種まき人 trigger family) carries a new reusable effect
// `AfterCraftMajorImprovementPlayOccupations { improvements, max_count }`.
// The offer opens through `PendingKind::AfterCraftImprovementPlayOccupation`
// (the B028 林学教育 free-play shape): only when a hand occupation is
// actually playable at fee 0 and the dispatch can represent a pause; the
// owner answers with an occupation-play `Detail` or declines (the printed
// 「〜出せる」 may), the accepted play runs through the canonical
// occupation-play helper at fee 0, and a confirmed play queues the
// follow-up offer while plays remain and a playable hand occupation exists
// (the E167 酪農家 queue pattern, so the owner's work step stays suspended
// until the grant is exhausted or declined). The headless one-shot default
// declines, so headless trajectories never stall or spend on the offer.
// Non-printed major improvements (fireplaces, ovens, the well) and
// renovations never trigger it.
//
// Spec: data/bga-card-specs/A131.json. Test contract:
// data/bga-card-tests/A131.json (A131-normal / A131-incomplete).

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
            CardEffect::AfterCraftMajorImprovementPlayOccupations {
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
    use crate::card_events::dispatch_after_clay_construction_with_accumulations;
    use crate::cards::{
        all_per_card_definitions, can_play, can_play_in_context, card_set_for_game,
        verified_band_a_cards, CardEffect, CardKind, CardRequirement, CardSet, CardState,
        PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Improvement, Player, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};
    use std::collections::{BTreeMap, BTreeSet};

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A131.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A131.json"
    ));

    fn a131_set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    fn owner_with_card() -> Player {
        let mut p = Player::new(0, 0);
        p.played_cards.push("A131".into());
        p
    }

    /// Runs the production clay-construction dispatch for the A131 owner
    /// (the same routing the real improvement purchase takes) and returns
    /// the post-dispatch owner plus the pending decision, if one opened.
    fn craft_dispatch(
        set: &CardSet,
        owner: &Player,
        improvement: Option<Improvement>,
        pause_permitted: bool,
    ) -> (Player, Option<PendingKind>) {
        craft_dispatch_with_hand(set, owner, improvement, pause_permitted, &[])
    }

    fn craft_dispatch_with_hand(
        set: &CardSet,
        owner: &Player,
        improvement: Option<Improvement>,
        pause_permitted: bool,
        hand0: &[&str],
    ) -> (Player, Option<PendingKind>) {
        let mut players = vec![owner.clone()];
        let previous = players[0].clone();
        let mut cards = CardState {
            hands: vec![
                hand0.iter().map(|held| held.to_string()).collect(),
                Vec::new(),
            ],
            ..CardState::default()
        };
        let mut market: Vec<Improvement> = Vec::new();
        let mut well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut accumulations: BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>> =
            BTreeMap::new();
        let mut budget = 64u32;
        let mut uses: BTreeMap<String, u32> = BTreeMap::new();
        let mut uses_game: BTreeMap<String, u32> = BTreeMap::new();
        let limits: BTreeMap<String, u32> = BTreeMap::new();
        let mut pending = None;
        let used = BTreeSet::new();
        dispatch_after_clay_construction_with_accumulations(
            set,
            0,
            &previous,
            improvement,
            &mut cards,
            &mut players,
            &mut accumulations,
            &mut market,
            &mut well,
            1,
            &used,
            &mut budget,
            &mut uses,
            &mut uses_game,
            &limits,
            &mut pending,
            pause_permitted,
        )
        .expect("clay-construction dispatch");
        let kind = pending.map(|decision| decision.kind);
        (players.into_iter().next().unwrap(), kind)
    }

    /// The printed definition, the committed spec JSON and the committed
    /// test contract must agree.
    #[test]
    fn a131_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "A131");
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "the occupation has no cost");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::AfterCraftMajorImprovementPlayOccupations {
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
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "工芸指南");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        for players in ["2", "3", "4"] {
            let expected = if players == "2" { "no" } else { "yes" };
            assert_eq!(
                spec["bga"]["eligibility"][players], expected,
                "ledger eligible_{players} must match the spec"
            );
        }
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_improvement");
        assert_eq!(effect["conditions"][0]["predicate"], "improvement_built_in");
        assert_eq!(
            effect["conditions"][0]["params"]["kinds"],
            serde_json::json!(["joinery", "pottery", "basketmakers_workshop"])
        );
        let step = &effect["steps"][0];
        assert_eq!(step["operation"], "grant_action");
        assert_eq!(step["target"], "owner");
        assert_eq!(step["params"]["action"], "play_occupation");
        assert_eq!(step["params"]["free"], true);
        assert_eq!(step["params"]["max_count"], 2);
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["duration"], "permanent");
        assert_eq!(effect["decision_owner"], "owner");
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("A131 contract");
        let cases: Vec<&serde_json::Value> =
            tests["cases"].as_array().expect("cases").iter().collect();
        assert_eq!(cases.len(), 2, "A131-normal and A131-incomplete");
        let normal = &tests["cases"][0];
        assert_eq!(normal["id"], "A131-normal");
        assert_eq!(normal["action"]["build_improvement"], "joinery");
        assert_eq!(normal["expected"]["free_occupations"], 2);
        let incomplete = &tests["cases"][1];
        assert_eq!(incomplete["id"], "A131-incomplete");
        assert_eq!(incomplete["action"]["build_improvement"], "fireplace");
        assert_eq!(incomplete["expected"]["free_occupations"], 0);
    }

    /// build.rs collects src/cards/per_card/*.rs automatically; the card
    /// must reach the band-A pool through all_per_card_definitions().
    #[test]
    fn a131_is_collected_by_the_generated_per_card_registration() {
        assert!(all_per_card_definitions()
            .iter()
            .any(|card| card.id == "A131"));
    }

    /// The MinimumPlayers(3) prerequisite keeps A131 out of 2-player games
    /// (ledger eligible_2=no, spec bga.eligibility "2": "no") while it stays
    /// reachable and playable at 3/4 players (the A127 間借り人 shape).
    #[test]
    fn a131_is_reachable_only_at_three_plus_players() {
        assert_eq!(
            all_per_card_definitions()
                .into_iter()
                .find(|card| card.id == "A131")
                .as_ref(),
            Some(&card_definition())
        );
        assert!(verified_band_a_cards().iter().any(|card| card.id == "A131"));
        assert!(card_set_for_game(2, true).definition("A131").is_none());
        assert!(card_set_for_game(3, true).definition("A131").is_some());
        assert!(card_set_for_game(4, true).definition("A131").is_some());

        let raw = CardSet {
            definitions: vec![card_definition()],
        };
        assert!(raw.projected_for_players(2).is_err());
        assert_eq!(raw.projected_for_players(3).unwrap().definitions.len(), 1);
        assert_eq!(raw.projected_for_players(4).unwrap().definitions.len(), 1);

        let set3 = card_set_for_game(3, true);
        let player = Player::new(0, 0);
        assert!(can_play(
            &set3,
            set3.definition("A131").unwrap(),
            &player,
            1,
            0
        ));
    }

    /// `A131-normal`: a Joinery build pauses the post-work chain for the
    /// up-to-2 free occupation plays while a playable hand occupation
    /// exists.
    #[test]
    fn a131_normal_joinery_build_offers_two_free_occupation_plays() {
        let set = a131_set();
        let (_, kind) = craft_dispatch_with_hand(
            &set,
            &owner_with_card(),
            Some(Improvement::Joinery),
            true,
            &["A131"],
        );
        assert_eq!(
            kind,
            Some(PendingKind::AfterCraftImprovementPlayOccupation {
                source_card: "A131".to_owned(),
                plays_remaining: 2,
            }),
            "the Joinery build offers both free plays"
        );
    }

    /// The same grant opens for a Pottery and a Basketmaker's Workshop
    /// build: every printed workshop qualifies.
    #[test]
    fn a131_pottery_and_basketry_builds_offer_too() {
        let set = a131_set();
        for built in [Improvement::Pottery, Improvement::Basketry] {
            let (_, kind) =
                craft_dispatch_with_hand(&set, &owner_with_card(), Some(built), true, &["A131"]);
            assert_eq!(
                kind,
                Some(PendingKind::AfterCraftImprovementPlayOccupation {
                    source_card: "A131".to_owned(),
                    plays_remaining: 2,
                }),
                "{built:?} is one of the printed workshops"
            );
        }
    }

    /// `A131-incomplete`: a non-printed major improvement (fireplace, oven,
    /// well) never opens the offer.
    #[test]
    fn a131_incomplete_non_printed_major_build_never_offers() {
        let set = a131_set();
        for built in [
            Improvement::Fireplace2,
            Improvement::ClayOven,
            Improvement::Well,
        ] {
            let (_, kind) =
                craft_dispatch_with_hand(&set, &owner_with_card(), Some(built), true, &["A131"]);
            assert_eq!(kind, None, "{built:?} is not one of the printed workshops");
        }
    }

    /// The one-shot headless apply cannot represent the pause, so the
    /// optional effect resolves without a decision (decline) instead — the
    /// B028 headless-default agreement.
    #[test]
    fn a131_headless_dispatch_resolves_without_a_decision() {
        let set = a131_set();
        let (_, kind) = craft_dispatch_with_hand(
            &set,
            &owner_with_card(),
            Some(Improvement::Joinery),
            false,
            &["A131"],
        );
        assert_eq!(kind, None, "no pause on the headless path");
    }

    /// The offer only opens while a hand occupation is actually playable at
    /// fee 0: an empty hand grants nothing (the printed 「〜出せる」 caps the
    /// plays, it never mandates them).
    #[test]
    fn a131_offer_requires_a_playable_hand_occupation() {
        let set = a131_set();
        let (_, kind) = craft_dispatch(&set, &owner_with_card(), Some(Improvement::Joinery), true);
        assert_eq!(kind, None, "no hand occupation, no offer");
    }

    /// The headless default of the decision declines: nothing is played and
    /// the state stays untouched.
    #[test]
    fn a131_headless_default_declines_the_offer() {
        let decision = crate::pending::PendingDecision::new(
            0,
            0,
            PendingKind::AfterCraftImprovementPlayOccupation {
                source_card: "A131".to_owned(),
                plays_remaining: 2,
            },
            String::new(),
            serde_json::json!({ "card": "A131" }),
        );
        assert_eq!(
            decision.kind.default_resolution(),
            Some(PendingResolution::AfterCraftImprovementPlayOccupation { detail: None }),
            "the printed may is declined headlessly"
        );
        // A non-occupation answer is refused.
        assert!(decision
            .validate_resolution(&PendingResolution::AfterCraftImprovementPlayOccupation {
                detail: Some(Detail::Plow { cell: 0 })
            })
            .is_err());
        assert!(decision
            .validate_resolution(&PendingResolution::AfterCraftImprovementPlayOccupation {
                detail: None
            })
            .is_ok());
        assert!(decision
            .validate_resolution(&PendingResolution::AfterCraftImprovementPlayOccupation {
                detail: Some(Detail::PlayOccupation {
                    card_id: "A110".to_owned()
                })
            })
            .is_ok());
    }

    /// One neutral filler placement (the B028 fill_one shape): the first
    /// vacant accumulation space, so the fillers never touch the improvement
    /// market and each seat acts exactly once per round.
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

    /// Production engine path (A074's proven fixture shape): the owner plays
    /// A131 through the Lessons action, builds the market's 家具製作所
    /// (Joinery) through the Major Improvement action, and the purchase
    /// pauses for the two free plays. Both accepted plays move hand
    /// occupations to the played area at fee 0 (no food leaves the supply),
    /// the second offer queues after the first, and a decline closes the
    /// grant. The game is 3-player: the MinimumPlayers(3) prerequisite makes
    /// A131 unreachable in a 2-player set.
    #[test]
    fn a131_production_joinery_build_pauses_for_two_free_plays() {
        let set = card_set_for_game(3, true);
        let mut hand0: Vec<String> = vec!["A131".to_owned()];
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement && hand0.len() < 8 && card.id != "A131" {
                hand0.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand0.len() < 14 && card.id != "A131" {
                hand0.push(card.id.clone());
            }
        }
        let mut hand1: Vec<String> = Vec::new();
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand1.len() < 7 && !hand0.contains(&card.id) {
                hand1.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement
                && hand1.len() < 14
                && !hand0.contains(&card.id)
            {
                hand1.push(card.id.clone());
            }
        }
        let mut hand2: Vec<String> = Vec::new();
        for card in &set.definitions {
            if card.kind == CardKind::Occupation
                && hand2.len() < 7
                && !hand0.contains(&card.id)
                && !hand1.contains(&card.id)
            {
                hand2.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement
                && hand2.len() < 14
                && !hand0.contains(&card.id)
                && !hand1.contains(&card.id)
            {
                hand2.push(card.id.clone());
            }
        }

        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 3,
                seed: 7,
                additional_action_space_enabled: false,
            },
            set,
            vec![hand0, hand1, hand2],
            0,
        )
        .expect("A131 scenario game setup");
        let owner = &mut game.public.players[0];
        owner.supply.set(Good::Wood, 4);
        owner.supply.set(Good::Stone, 4);

        // Play A131 from hand through the Lessons action (the first
        // occupation play is free).
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "A131".to_owned(),
            },
        })
        .expect("playing A131 should succeed");
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "A131"));

        // Actions alternate: seats 1 and 2 take neutral filler placements so
        // the turn comes back to the owner for the Joinery build.
        fill_one(&mut game);
        fill_one(&mut game);

        let food_before = game.public.players[0].supply.food;
        let transition = game
            .apply_with_decisions(Action {
                space: Space::MajorImprovement,
                detail: Detail::Buy {
                    improvement: Improvement::Joinery,
                    instant_bake: 0,
                },
            })
            .expect("building the market's Joinery should succeed");
        assert!(
            game.public.players[0]
                .improvements
                .contains(&Improvement::Joinery),
            "the purchase is committed before the offer pauses"
        );
        let Transition::Paused(decision) = transition else {
            panic!("the Joinery build must pause for the free-play offer");
        };
        let PendingKind::AfterCraftImprovementPlayOccupation {
            source_card,
            plays_remaining,
        } = &decision.kind
        else {
            panic!("expected the A131 free-play offer, got {:?}", decision.kind);
        };
        assert_eq!(source_card, "A131");
        assert_eq!(*plays_remaining, 2);

        // The first accepted play moves one hand occupation to the played
        // area at fee 0 and queues the follow-up offer.
        let first = first_playable_occupation(&game, "A131");
        let hand_before = game.cards.hands[0].len();
        let transition = game
            .resolve_pending_and_resume(PendingResolution::AfterCraftImprovementPlayOccupation {
                detail: Some(Detail::PlayOccupation {
                    card_id: first.clone(),
                }),
            })
            .expect("the first free play resolves");
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == &first));
        assert_eq!(
            game.public.players[0].supply.food, food_before,
            "the free play pays no occupation cost"
        );
        let Transition::Paused(follow_up) = transition else {
            panic!("the second free play must be queued after the first");
        };
        let PendingKind::AfterCraftImprovementPlayOccupation {
            source_card: follow_card,
            plays_remaining: follow_count,
        } = &follow_up.kind
        else {
            panic!(
                "expected the A131 follow-up offer, got {:?}",
                follow_up.kind
            );
        };
        assert_eq!(follow_card, "A131");
        assert_eq!(*follow_count, 1);
        assert_eq!(game.cards.hands[0].len(), hand_before - 1);

        // The second accepted play exhausts the grant: no more offers and
        // the work step completes.
        let second = first_playable_occupation(&game, "A131");
        let transition = game
            .resolve_pending_and_resume(PendingResolution::AfterCraftImprovementPlayOccupation {
                detail: Some(Detail::PlayOccupation {
                    card_id: second.clone(),
                }),
            })
            .expect("the second free play resolves");
        assert_eq!(transition, Transition::Completed);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == &second));
        assert_eq!(
            game.public.players[0].supply.food, food_before,
            "neither free play paid an occupation cost"
        );
        assert!(!game.has_pending(), "the grant is exhausted");
    }

    /// A decline closes the grant: no occupation is played and the work step
    /// completes without a follow-up offer.
    #[test]
    fn a131_decline_closes_the_grant() {
        let set = card_set_for_game(3, true);
        let mut hand0: Vec<String> = vec!["A131".to_owned()];
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement && hand0.len() < 8 && card.id != "A131" {
                hand0.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand0.len() < 14 && card.id != "A131" {
                hand0.push(card.id.clone());
            }
        }
        let mut hand1: Vec<String> = Vec::new();
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand1.len() < 7 && !hand0.contains(&card.id) {
                hand1.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement
                && hand1.len() < 14
                && !hand0.contains(&card.id)
            {
                hand1.push(card.id.clone());
            }
        }
        let mut hand2: Vec<String> = Vec::new();
        for card in &set.definitions {
            if card.kind == CardKind::Occupation
                && hand2.len() < 7
                && !hand0.contains(&card.id)
                && !hand1.contains(&card.id)
            {
                hand2.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement
                && hand2.len() < 14
                && !hand0.contains(&card.id)
                && !hand1.contains(&card.id)
            {
                hand2.push(card.id.clone());
            }
        }

        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 3,
                seed: 7,
                additional_action_space_enabled: false,
            },
            set,
            vec![hand0, hand1, hand2],
            0,
        )
        .expect("A131 decline game setup");
        let owner = &mut game.public.players[0];
        owner.supply.set(Good::Wood, 4);
        owner.supply.set(Good::Stone, 4);

        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "A131".to_owned(),
            },
        })
        .expect("playing A131 should succeed");
        fill_one(&mut game);
        fill_one(&mut game);

        let played_before = game.public.players[0].played_cards.len();
        let hand_before = game.cards.hands[0].len();
        let transition = game
            .apply_with_decisions(Action {
                space: Space::MajorImprovement,
                detail: Detail::Buy {
                    improvement: Improvement::Joinery,
                    instant_bake: 0,
                },
            })
            .expect("building the market's Joinery should succeed");
        assert!(matches!(transition, Transition::Paused(_)));
        game.resolve_pending_and_resume(PendingResolution::AfterCraftImprovementPlayOccupation {
            detail: None,
        })
        .expect("declining the offer resumes the work step");
        assert_eq!(
            game.public.players[0].played_cards.len(),
            played_before,
            "a decline plays nothing"
        );
        assert_eq!(game.cards.hands[0].len(), hand_before);
        assert!(!game.has_pending(), "the grant is closed by the decline");
    }

    /// The first hand occupation that is actually playable at fee 0 (the
    /// same gate the offer used), never A131 itself.
    fn first_playable_occupation(game: &Game, played: &str) -> String {
        let owner = &game.public.players[0];
        game.cards
            .hands
            .first()
            .and_then(|hand| {
                hand.iter()
                    .filter(|held| held.as_str() != played && held.as_str() != "A086")
                    .find(|held| {
                        game.card_set.definition(held).is_some_and(|card| {
                            card.kind == CardKind::Occupation
                                && can_play_in_context(
                                    &game.card_set,
                                    card,
                                    owner,
                                    crate::cards::CardPlayContext::with_worker_spaces(
                                        game.public.round,
                                        Some(&game.public.used),
                                    ),
                                    0,
                                )
                        })
                    })
                    .cloned()
            })
            .expect("a playable hand occupation exists")
    }
}
