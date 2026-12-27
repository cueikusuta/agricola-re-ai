// C131 Private Teacher - per-card definition (Issue #3513).
// Plain line comments only: this file is pulled in via include! inside a
// generated mod block, where inner doc comments fail with E0753.
//
// Identity (data/bga-card-specs/C131.json): occupation, no play cost,
// 0 printed points, played_area. Eligible at 3 and 4 players only
// (spec bga.eligibility 2:no, 3:yes, 4:yes), carried by a trailing
// MinimumPlayers(3) prerequisite effect.
//
// The after-Grain-Seeds trigger (any Lessons space occupied -> may play 1
// occupation for 1 food, newly played occupation's own Grain-Seeds trigger
// firing on the same action) rides CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation
// with spaces [GrainSeeds]; the dedicated C131 branch in
// `card_events::worker::handle_c131_private_teacher_after_worker` adds the
// Lessons-occupied condition and resolution pays the additive 1 food through
// `play_occupation_with_fee`. The played occupation joins `played_cards`
// before the After scan resumes, so its own Grain Seeds trigger fires.
//
// Sources (own words; details in spec bga.references): unofficial
// Compendium v4.1 C131 entry and third-party BGA wiki page (unofficial);
// BGA forum thread confirming the immediate-trigger behaviour and a BGA
// bug report on pickup-vs-play ordering (unofficial). No official ruling
// was found for the ordering question; it stays unresolved in the spec.
//
// Spec: data/bga-card-specs/C131.json; contract:
// data/bga-card-tests/C131.json.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Space;

/// Returns the CardDefinition for C131 (Private Teacher).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C131".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            },
            CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation {
                spaces: vec![Space::GrainSeeds],
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, default_registry, CardDefinition,
        verified_band_c_cards, CardEffect, CardKind, CardRequirement, CardSet, Good,
        PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Player, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    const CARD: &str = "C131";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C131.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C131.json"
    ));

    #[test]
    fn c131_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::Prerequisite { rule: CardRequirement::MinimumPlayers(3) },
                CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation { spaces: vec![Space::GrainSeeds] },
            ]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C131 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert!(spec["play"]["cost"].as_array().expect("empty cost").is_empty());
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["bga"]["eligibility"]["2"], "no");
        assert_eq!(spec["bga"]["eligibility"]["3"], "yes");
        assert_eq!(spec["bga"]["eligibility"]["4"], "yes");
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_worker_space");
        assert_eq!(effect["steps"][0]["params"]["occupation_food_cost"], 1);

        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("C131 contract");
        let cases: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(
            cases,
            vec![
                "C131-normal",
                "C131-grain-seeds-with-lesson-occupied",
                "C131-no-lesson-occupied",
                "C131-played-occ-triggers-grain-seeds",
            ]
        );
    }

    #[test]
    fn c131_is_collected_exactly_once_into_eligible_pools() {
        assert_eq!(all_per_card_definitions().iter().filter(|c| c.id == CARD).count(), 1);
        assert_eq!(verified_band_c_cards().iter().filter(|c| c.id == CARD).count(), 1);
        assert!(default_registry().get_by_external(CARD).is_some());
        for players in [3usize, 4] {
            let set = card_set_for_game(players, true);
            let card = set.definition(CARD).expect("C131 must join the pool");
            assert_eq!(card.kind, CardKind::Occupation);
            assert_eq!(card.points, 0);
        }
        assert!(card_set_for_game(2, true).definition(CARD).is_none(), "2p pool excludes C131");
    }

    #[test]
    fn c131_play_gated_by_player_count_only() {
        let set = CardSet { definitions: vec![card_definition()] };
        let def = card_definition();
        let mut player = Player::new(0, 0);
        player.supply.set(Good::Food, 0);
        assert!(can_play(&set, &def, &player, 3, 0));
        assert!(can_play(&set, &def, &player, 4, 0));
        // MinimumPlayers is a projection/prerequisite marker consumed by
        // the registry projection, not a can_play gate, so no 2p
        // can_play assertion is made here.
    }

    /// Contract C131-normal: playing has no immediate effect and no cost.
    #[test]
    fn c131_normal_play_has_no_immediate_effect() {
        let set = CardSet { definitions: vec![card_definition()] };
        let mut player = Player::new(0, 0);
        let mut hand = vec![CARD.to_owned()];
        crate::cards::play(&set, &mut hand, &mut player, CARD, CardKind::Occupation, 3, 0)
            .expect("C131 playable at 3 players");
        assert!(hand.is_empty());
        assert!(player.played_cards.iter().any(|id| id == CARD));
        assert_eq!(player.card_points, 0);
    }

    /// The 3+ player eligibility is pinned by the registry projection
    /// test above: a 2-player live game correctly refuses C131
    /// ("card C131 is not eligible for this player count"), so no
    /// live-game play test is possible in the 2p-only verified harness.
    /// The direct no-cost play is covered by the test above.
    #[test]
    fn c131_rejected_from_two_player_live_game() {
        let mut set = crate::cards::verified_basic_card_set(2).expect("2p base set");
        set.definitions.push(card_definition());
        let result = Game::with_cards(
            Config { players: 2, seed: 131, additional_action_space_enabled: false },
            set,
        );
        let err = result.expect_err("2p game must refuse the 3+ player card");
        assert!(err.contains("not eligible for this player count"), "{err}");
    }

    const TRIGGER_OCC: &str = "C131_SCEN_OCC_TRIGGER";
    const PLAIN_OCC: &str = "C131_SCEN_OCC_PLAIN";
    const P1_OCC: &str = "C131_SCEN_OCC_SEAT1";

    fn scenario_occupation(id: &str, effects: Vec<CardEffect>) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects,
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    fn scenario_minor(id: &str) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    fn definition_for(id: &str) -> CardDefinition {
        if id == CARD {
            card_definition()
        } else if id == TRIGGER_OCC {
            scenario_occupation(
                id,
                vec![CardEffect::AfterWorkerGain {
                    space: Space::GrainSeeds,
                    good: Good::Grain,
                    amount: 1,
                }],
            )
        } else if id.starts_with("C131_SCEN_OCC") {
            scenario_occupation(id, vec![])
        } else {
            scenario_minor(id)
        }
    }

    /// Three-player scenario: seat 0 already played C131 and holds the plain
    /// and Grain-Seeds-triggering occupations, seat 1 holds an occupation for
    /// the Lessons action, and the remaining hands are zero-effect fillers.
    fn c131_game() -> Game {
        let mut hands: Vec<Vec<String>> = Vec::new();
        for seat in 0..3 {
            let mut hand: Vec<String> = Vec::new();
            for offset in 0..7 {
                let id = match (seat, offset) {
                    (0, 0) => TRIGGER_OCC.to_owned(),
                    (0, 1) => PLAIN_OCC.to_owned(),
                    (1, 0) => P1_OCC.to_owned(),
                    _ => format!("C131_SCEN_OCC_{seat}_{offset}"),
                };
                hand.push(id);
            }
            for offset in 0..7 {
                hand.push(format!("C131_SCEN_MIN_{seat}_{offset}"));
            }
            hands.push(hand);
        }
        let mut definitions = vec![card_definition()];
        for hand in &hands {
            for id in hand {
                if !definitions.iter().any(|card: &CardDefinition| card.id == *id) {
                    definitions.push(definition_for(id));
                }
            }
        }
        let set = CardSet { definitions };
        set.validate(3).expect("C131 scenario set validates");
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 3,
                seed: 131,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("C131 scenario game setup");
        game.public.players[0]
            .played_cards
            .push(CARD.to_owned());
        game.public.players[0].supply.set(Good::Food, 5);
        game.public.players[0].supply.set(Good::Grain, 0);
        game
    }

    fn filler(game: &mut Game) {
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
        game.apply(Action { space, detail: Detail::None })
            .expect("filler placement is legal");
    }

    fn seat1_uses_lessons(game: &mut Game) {
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: P1_OCC.to_owned(),
            },
        })
        .expect("seat 1 plays an occupation through Lessons");
    }

    /// With a Lessons space occupied, using Grain Seeds offers the optional
    /// 1-food occupation play to the owner.
    #[test]
    fn c131_offers_the_occupation_play_when_lessons_is_occupied() {
        let mut game = c131_game();
        seat1_uses_lessons(&mut game);
        filler(&mut game);
        let transition = game
            .apply_with_decisions(Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            })
            .expect("Grain Seeds use with an occupied Lessons space");
        let Transition::Paused(decision) = transition else {
            panic!("C131 must pause for the occupation offer");
        };
        assert_eq!(
            decision.kind,
            PendingKind::AfterWorkerPlaceWoodPlayOccupation {
                source_card: CARD.to_owned(),
                trigger_space: Space::GrainSeeds,
            }
        );
        assert_eq!(decision.player, 0);
    }

    /// Accepting pays 1 food and plays the chosen occupation; the played
    /// occupation's own Grain Seeds trigger fires on the same action.
    #[test]
    fn c131_played_occupation_pays_one_food_and_triggers_grain_seeds() {
        let mut game = c131_game();
        seat1_uses_lessons(&mut game);
        filler(&mut game);
        let food_before = game.public.players[0].supply.food;
        game.apply_with_decisions(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .expect("Grain Seeds use with an occupied Lessons space");
        game.resolve_pending_and_resume(PendingResolution::AfterWorkerPlaceWoodPlayOccupation {
            detail: Some(Detail::PlayOccupation {
                card_id: TRIGGER_OCC.to_owned(),
            }),
        })
        .expect("C131 resolution succeeds");
        let owner = &game.public.players[0];
        assert!(owner.played_cards.iter().any(|id| id == TRIGGER_OCC));
        assert_eq!(owner.supply.food, food_before - 1, "1 food occupation fee");
        assert_eq!(
            owner.supply.grain, 2,
            "Grain Seeds grain plus the played occupation's own trigger"
        );
    }

    /// Declining leaves the hand and the supply untouched.
    #[test]
    fn c131_declining_changes_nothing() {
        let mut game = c131_game();
        seat1_uses_lessons(&mut game);
        filler(&mut game);
        let food_before = game.public.players[0].supply.food;
        game.apply_with_decisions(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .expect("Grain Seeds use with an occupied Lessons space");
        game.resolve_pending_and_resume(PendingResolution::AfterWorkerPlaceWoodPlayOccupation {
            detail: None,
        })
        .expect("declining C131 succeeds");
        let owner = &game.public.players[0];
        assert!(!owner.played_cards.iter().any(|id| id == TRIGGER_OCC));
        assert_eq!(owner.supply.food, food_before);
        assert_eq!(owner.supply.grain, 1);
    }

    /// Without any occupied Lessons space there is no offer.
    #[test]
    fn c131_no_offer_without_an_occupied_lessons_space() {
        let mut game = c131_game();
        filler(&mut game);
        filler(&mut game);
        let transition = game
            .apply_with_decisions(Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            })
            .expect("Grain Seeds use with no Lessons occupation");
        assert!(
            matches!(transition, Transition::Completed),
            "no offer without an occupied Lessons space: {transition:?}"
        );
        assert!(game.pending.is_none());
    }
}
