// C042 激しい空腹 (Ravenous Hunger) - per-card definition (Issue #3595).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, authoritative):
//   アクションスペース「野菜の種」を使用するたび、その直後、累積スペースに
//   他の人物1人を配置してもよい。さらに、追加でそこに累積する種類の品物1を得る。
// Immediately after each use of the Vegetable Seeds action space, you may
// place another person on an accumulation space; additionally gain 1 good
// of the kind accumulating there.
//
// Cost: 1 grain. Printed points: 0. Prerequisite: none. Post-play
// destination: `played_area` (only minor improvements 001-009 pass left).
//
// Rulings & sources checked (AGENTS.md #3):
// - Primary (official printed text): ledger row C042
//   (`data/bga-card-base-ledger.csv`) and `data/bga-card-specs/C042.json`
//   (effect split: optional `grant_action` on an accumulation space plus
//   `gain_resource` of the accumulating kind, trigger `after_worker_space`
//   on Vegetable Seeds, `per_use`, permanent).
// - Secondary / unofficial corroborating sources:
//   - Agricola (Revised Edition) Unofficial Compendium v4.1 (en, unofficial,
//     https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1,
//     2026-12-25 check): "Immediately after each time you use the Vegetable
//     Seeds action space, you can place another person on an accumulation
//     space and get 1 additional good of the accumulating type."
//   - BGA Agricola card wiki (ja, unofficial, third-party wiki mirroring
//     BGA card data, https://agricola.cloudfree.jp/?p=3047, fetched
//     2026-12-25): same printed text and cost 1 grain; its commentary
//     ("石2→石3とか牛1→牛2") confirms the additional gain also applies on
//     animal markets, i.e. the bonus is 1 animal of the market species
//     there, not only goods.
//   - titanxxh/open-agricola (en, unofficial OSS implementation,
//     shared/cards/C/C042_RavenousHunger.ts, fetched 2026-12-25): the extra
//     placement is constrained to accumulation spaces, requires a person
//     left to place, and the +1 gain is paid after the placement for every
//     accumulating kind of the chosen space (animals included).
// - In-repo foundation: `src/worker_placement_t3_ops.rs` already carries
//   the C042 rule helpers (`c042_can_place_after_vegetable_seeds`,
//   `c042_accumulated_good_gain`, `c042_trigger_after_vegetable_seeds`);
//   `c042_accumulated_good_gain` returns `None` on animal markets because
//   animals ride the animal-placement pipeline, which the resolution arm
//   below uses instead.
//
// Mechanism: `CardEffect::AfterWorkerSpaceExtraAccumulationPlacement`
// (appended at the enum tail). The after-worker handler offers the
// placement as an `after_worker_optional` pending decision naming the
// unused accumulation spaces; confirming places the person, takes the
// space's accumulation, and pays the printed additional good/animal in
// `Game::apply_c042_extra_accumulation_placement` (the C125
// direct-placement shape). The placement counts against the normal worker
// quota, so it requires a person left to place. The headless one-shot
// path declines (B094/B017 precedent, listed in
// `PendingDecision::default_resolution`).
//
// Accepted level-1 boundary (same shape as C125): the extra placement is a
// rules placement resolved inside the pending resume, so other cards'
// after-worker triggers do not fire on it. Issue #3984 added the Web
// target-space picker; the engine resolution still accepts `"space"` (and
// for animal markets `"animal_plan"`) and falls back to the first available
// candidate. The remaining after-worker boundary is a known fidelity
// limitation recorded in `data/bga-card-specs/C042.json` notes.
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`; `verified_band_c_cards()` chains every
// C-prefixed per-card definition, so the card joins the band-C pool
// exactly once. Test contract: data/bga-card-tests/C042.json
// (C042-vegetable-seeds-bonus, C042-legal-play).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::{Good, Space};

/// Returns the CardDefinition for C042 激しい空腹 (Ravenous Hunger).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C042".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Grain, 1)],
        points: 0,
        effects: vec![CardEffect::AfterWorkerSpaceExtraAccumulationPlacement {
            card_id: "C042".to_owned(),
            spaces: vec![Space::VegetableSeeds],
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, play, verified_band_c_cards,
        verified_basic_card_set, CardEffect, CardKind, CardSet, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Animal, Config, Game, Good, Player, RoundCard, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};
    use crate::registry::build_default_registry;

    const CARD: &str = "C042";
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C042.json"
    ));

    fn c042_set() -> CardSet {
        // The verified 2-player base set satisfies the engine's
        // deck-completeness rule; the per-card definition is pushed so the
        // card is present even if the pool composition changes.
        let mut set = verified_basic_card_set(2).expect("verified 2-player set");
        if set.definition(CARD).is_none() {
            set.definitions.push(card_definition());
        }
        set
    }

    fn own(game: &mut Game, player: usize, card_id: &str) {
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != card_id);
        }
        game.cards.undealt.retain(|id| id != card_id);
        game.public.players[player]
            .played_cards
            .push(card_id.to_owned());
    }

    /// Reveal Vegetable Seeds in the current round by swapping it with the
    /// dealt round card, keeping the round-deck invariants `Game::validate`
    /// enforces during the resume (`revealed.len() == round` and
    /// `revealed ∪ hidden_round_deck == RoundCard::ALL`).
    fn reveal_vegetable_seeds(game: &mut Game) {
        if !game.public.revealed.contains(&RoundCard::VegetableSeeds) {
            if let Some(pos) = game
                .hidden_round_deck
                .iter()
                .position(|card| *card == RoundCard::VegetableSeeds)
            {
                let displaced = game.public.revealed[0];
                game.public.revealed[0] = RoundCard::VegetableSeeds;
                game.hidden_round_deck[pos] = displaced;
            }
        }
    }

    /// Two-player game where seat 0 owns C042 and still has a second person
    /// to place this round.
    fn c042_game(seed: u64) -> Game {
        let set = c042_set();
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("C042 scenario game setup");
        own(&mut game, 0, CARD);
        reveal_vegetable_seeds(&mut game);
        game.public.active_player = 0;
        game.public.work_quota[0] = 2;
        game
    }

    fn use_vegetable_seeds(game: &mut Game) -> Transition {
        game.apply_with_decisions(Action {
            space: Space::VegetableSeeds,
            detail: Detail::None,
        })
        .expect("Vegetable Seeds use resolves or pauses on the C042 offer")
    }

    fn offer_candidates(game: &Game) -> Vec<Space> {
        match &game.pending.as_ref().expect("C042 offer pending").kind {
            PendingKind::Custom {
                source_card,
                payload,
            } => {
                assert_eq!(source_card, CARD);
                assert_eq!(
                    payload.get("action").and_then(|v| v.as_str()),
                    Some("c042_extra_accumulation_placement")
                );
                serde_json::from_value(
                    payload
                        .get("candidate_spaces")
                        .expect("offer names candidate spaces")
                        .clone(),
                )
                .expect("candidate spaces decode")
            }
            other => panic!("unexpected pending kind: {other:?}"),
        }
    }

    #[test]
    fn c042_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, "C042");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Grain, 1)]);
        assert_eq!(definition.points, 0);
        assert_eq!(
            definition.effects,
            vec![CardEffect::AfterWorkerSpaceExtraAccumulationPlacement {
                card_id: "C042".to_owned(),
                spaces: vec![Space::VegetableSeeds],
            }]
        );
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
    }

    #[test]
    fn c042_is_collected_by_the_generated_per_card_registration() {
        assert!(all_per_card_definitions()
            .iter()
            .any(|card| card.id == "C042"));
        assert!(verified_band_c_cards().iter().any(|card| card.id == "C042"));
        assert!(card_set_for_game(2, true).definition("C042").is_some());
        let registry = build_default_registry().expect("default registry must build");
        assert!(registry.card_id("C042").is_some());
    }

    /// Contract C042-legal-play: without the printed grain the card refuses
    /// to play; with it, the play pays the grain and the card sits in the
    /// owner's played area.
    #[test]
    fn c042_legal_play_pays_one_grain() {
        let set = c042_set();
        let card = set.definition(CARD).expect("C042 registered");
        let mut player = Player::new(0, 0);
        assert!(!can_play(&set, card, &player, 1, 0));
        player.supply.set(Good::Grain, 1);
        assert!(can_play(&set, card, &player, 1, 0));

        let mut hand = vec![CARD.to_owned()];
        play(
            &set,
            &mut hand,
            &mut player,
            CARD,
            CardKind::MinorImprovement,
            1,
            0,
        )
        .expect("C042 plays with 1 grain");
        assert_eq!(player.supply.get(Good::Grain), 0);
        assert!(player.played_cards.iter().any(|id| id == CARD));
        assert!(hand.is_empty());
    }

    #[test]
    fn c042_contract_cases_stay_named() {
        for required in ["C042-vegetable-seeds-bonus", "C042-legal-play"] {
            assert!(CONTRACT.contains(required), "{required} must stay");
        }
    }

    /// Using Vegetable Seeds pauses on the C042 offer naming the unused
    /// accumulation spaces (and never Vegetable Seeds itself); nothing is
    /// gained before the owner answers.
    #[test]
    fn c042_offers_unused_accumulation_spaces_after_vegetable_seeds() {
        let mut game = c042_game(4201);
        let step = use_vegetable_seeds(&mut game);
        assert!(matches!(step, Transition::Paused(_)));
        let candidates = offer_candidates(&game);
        for space in [Space::Forest, Space::ClayPit, Space::ReedBank] {
            assert!(candidates.contains(&space), "{space:?} must be offered");
        }
        assert!(!candidates.contains(&Space::VegetableSeeds));
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 0);
    }

    /// Contract C042-vegetable-seeds-bonus (goods space): confirming Forest
    /// places the second person there, pays the whole Forest accumulation,
    /// and additionally gains 1 wood of the accumulating kind.
    #[test]
    fn c042_confirming_forest_places_person_and_pays_bonus_wood() {
        let mut game = c042_game(4202);
        let forest_before = game
            .public
            .accumulations
            .get(&Space::Forest)
            .copied()
            .unwrap_or(0);
        assert!(matches!(use_vegetable_seeds(&mut game), Transition::Paused(_)));
        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed": true, "space": Space::Forest}),
            })
            .expect("confirming C042 on Forest resolves");
        assert!(matches!(transition, Transition::Completed));
        assert!(!game.has_pending());
        assert_eq!(game.public.players[0].supply.get(Good::Vegetable), 1);
        assert_eq!(
            game.public.players[0].supply.get(Good::Wood),
            forest_before + 1,
            "the whole accumulation plus the printed additional wood"
        );
        assert_eq!(
            game.public.accumulations.get(&Space::Forest).copied(),
            None,
            "the Forest pile is fully taken"
        );
        assert_eq!(game.public.workers_placed[0], 2);
        assert!(game.public.used.contains(&Space::Forest));
    }

    #[test]
    fn c042_saved_pause_replays_the_same_placement_and_turn() {
        let mut game = c042_game(4202);
        assert!(matches!(use_vegetable_seeds(&mut game), Transition::Paused(_)));
        let saved = game.save_json().unwrap();
        // This fixture installs C042 and swaps round cards outside the log.
        // Round-trip the snapshot and replay just the pending event.
        let mut replay: Game = serde_json::from_str(&saved).unwrap();
        assert_eq!(replay.pending(), game.pending());
        let resolution = PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": true, "space": Space::Forest}),
        };
        let mut preview = game.clone();
        let projected = preview.preview_pending_room_event(resolution.clone()).unwrap();
        let actual = game.resolve_pending_and_resume(resolution.clone()).unwrap();
        let replayed = replay
            .replay_pending_room_event(resolution, None, &game.state_hash())
            .unwrap();
        assert!(matches!(projected, Transition::Completed));
        assert!(matches!(actual, Transition::Completed));
        assert!(matches!(replayed, Transition::Completed));
        for other in [&preview, &replay] {
            assert_eq!(other.public, game.public);
            assert_eq!(other.pending(), game.pending());
            assert_eq!(other.event_budget, game.event_budget);
            assert_eq!(other.next_decision_id, game.next_decision_id);
        }
    }

    /// Without a named target the resolution falls back to the first
    /// still-available candidate (Forest, the canonical first offer).
    #[test]
    fn c042_confirming_without_a_target_uses_the_first_candidate() {
        let mut game = c042_game(4203);
        let forest_before = game
            .public
            .accumulations
            .get(&Space::Forest)
            .copied()
            .unwrap_or(0);
        assert!(matches!(use_vegetable_seeds(&mut game), Transition::Paused(_)));
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": true}),
        })
        .expect("confirming C042 without a target resolves");
        assert_eq!(
            game.public.players[0].supply.get(Good::Wood),
            forest_before + 1
        );
        assert_eq!(game.public.workers_placed[0], 2);
    }

    /// Declining the printed "may" changes nothing beyond the Vegetable
    /// Seeds take itself: no second placement, no bonus, pile intact.
    #[test]
    fn c042_declining_places_no_person_and_gains_no_bonus() {
        let mut game = c042_game(4204);
        let forest_before = game
            .public
            .accumulations
            .get(&Space::Forest)
            .copied()
            .unwrap_or(0);
        assert!(matches!(use_vegetable_seeds(&mut game), Transition::Paused(_)));
        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed": false}),
            })
            .expect("declining C042 resolves");
        assert!(matches!(transition, Transition::Completed));
        assert_eq!(game.public.players[0].supply.get(Good::Vegetable), 1);
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 0);
        assert_eq!(
            game.public.accumulations.get(&Space::Forest).copied(),
            Some(forest_before)
        );
        // After the resume the triggering placement has committed exactly once.
        assert_eq!(game.public.workers_placed[0], 1);
    }

    /// Naming a non-accumulation space is rejected and leaves the paused
    /// state untouched (the snapshot restore keeps the offer alive).
    #[test]
    fn c042_confirming_a_non_accumulation_space_is_rejected() {
        let mut game = c042_game(4205);
        assert!(matches!(use_vegetable_seeds(&mut game), Transition::Paused(_)));
        let before = game.save_json().unwrap();
        let result = game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": true, "space": Space::VegetableSeeds}),
        });
        assert!(result.is_err(), "Vegetable Seeds is not an accumulation space");
        assert_eq!(game.save_json().unwrap(), before);
        assert!(game.has_pending(), "the offer survives a rejected answer");
        // At this first-segment pause the triggering Vegetable Seeds
        // placement is not yet committed (space_applied == false), so the
        // placed count is still 0; it commits once on resume.
        assert_eq!(game.public.workers_placed[0], 0);
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 0);
    }

    /// With no person left to place this round, confirming is rejected
    /// (the printed "another person" must exist); declining still works.
    #[test]
    fn c042_confirming_without_a_person_left_is_rejected() {
        let mut game = c042_game(4206);
        game.public.work_quota[0] = 1;
        assert!(matches!(use_vegetable_seeds(&mut game), Transition::Paused(_)));
        let result = game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": true, "space": Space::Forest}),
        });
        assert!(result.is_err(), "no unplaced person remains this round");
        // Still 0 at the pause: the triggering placement commits on resume.
        assert_eq!(game.public.workers_placed[0], 0);
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 0);
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": false}),
        })
        .expect("declining after a rejected confirmation resolves");
        assert!(!game.has_pending());
    }

    /// Only the owner's Vegetable Seeds use triggers the offer: another
    /// player using the space leaves the owner's supply untouched and the
    /// turn simply completes.
    #[test]
    fn c042_does_not_trigger_on_another_players_vegetable_seeds() {
        let set = c042_set();
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 4207,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("C042 scenario game setup");
        own(&mut game, 1, CARD);
        reveal_vegetable_seeds(&mut game);
        game.public.active_player = 0;
        game.public.work_quota[0] = 2;
        let step = use_vegetable_seeds(&mut game);
        assert!(matches!(step, Transition::Completed));
        assert!(!game.has_pending());
        assert_eq!(game.public.players[1].supply.get(Good::Wood), 0);
        assert_eq!(game.public.players[1].supply.get(Good::Vegetable), 0);
    }

    /// Animal market: with Sheep Market revealed and 1 sheep standing,
    /// confirming it places the second person there and additionally gains
    /// 1 sheep (the market sheep plus the printed bonus). The deterministic
    /// auto-plan keeps one sheep as the pet and discards the overflow,
    /// matching the engine's other automatic animal gains.
    #[test]
    fn c042_confirming_an_animal_market_pays_the_bonus_animal() {
        let mut game = c042_game(4208);
        game.public.round = 2;
        if let Some(pos) = game
            .hidden_round_deck
            .iter()
            .position(|card| *card == RoundCard::SheepMarket)
        {
            let sheep_market = game.hidden_round_deck.remove(pos);
            game.public.revealed.push(sheep_market);
        }
        assert!(game.public.revealed.contains(&RoundCard::SheepMarket));
        game.public
            .animal_accumulations
            .insert(Space::SheepMarket, 1);
        assert!(matches!(use_vegetable_seeds(&mut game), Transition::Paused(_)));
        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed": true, "space": Space::SheepMarket}),
            })
            .expect("confirming C042 on Sheep Market resolves");
        assert!(matches!(transition, Transition::Completed));
        assert_eq!(game.public.players[0].pet, Some(Animal::Sheep));
        assert_eq!(
            game.public.animal_accumulations.get(&Space::SheepMarket),
            None,
            "the market pile is fully taken"
        );
        assert_eq!(game.public.workers_placed[0], 2);
        assert!(game.public.used.contains(&Space::SheepMarket));
    }
}
