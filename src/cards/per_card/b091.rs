// B091 鋤手助手 (Assistant Tiller) - per-card definition (Issue #3120).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source for this card):
//   「日雇い労働者」のアクションスペースを使うたびに、追加で畑を1つ耕すことができる。
// ("Each time you use the Day Laborer action space, you may plow an
// additional field.")
//
// Cost: none (ledger `cost = none`, spec `play.cost = []`), no prerequisite
// (ledger `prerequisite = none`, spec `play.prerequisites = []`), 0 printed
// points. The printed 「できる」 wording makes the extra plow optional: every
// Day Laborer use offers one free additional plow, a decline changes nothing
// and nothing is paid (spec effect `optional = true`, `frequency =
// every_use`, `decision_owner = owner`). `post_play.destination` is
// `played_area` (Issue #715: only the per-deck cards 001-009 pass left, so
// this occupation stays in front of its owner).
//
// Vocabulary: the whole effect is existing vocabulary, so no new CardEffect
// variant or dispatcher change is needed — `CardEffect::PlowField` with
// `PlowFieldTrigger::AfterWorkerSpaces(vec![Space::DayLaborer])`, amount 1,
// optional, no cost, riding the shared PlowField -> PendingKind::PlowFields
// decision route (the A091/B090/C020 family; the registry indexes the card
// under EventKind::WorkerPlaced).
//
// Spec: data/bga-card-specs/B091.json (review.status `bga_checked`,
// unresolved_fields [], test_case_ids B091-normal / B091-not-triggered /
// B091-decline; the spec's BGA wiki agricola.cloudfree.jp ?p=3166 is a
// secondary cross-check, not an official source).
// Test contract: data/bga-card-tests/B091.json.
//
// Moved from src/cards/band_b.rs (`verified_b_afterworker_simple_cards`)
// into this file per Issue #3120's one-card-one-file rule: a second id
// literal there would be a duplicate definition site that
// scripts/audit_card_reachability.py --check rejects. Registered through
// build.rs's per-card collector: `verified_band_a_cards` appends
// `all_per_card_definitions()`, so B091 keeps reaching the default registry
// pool without any band-file entry, and the band test suites for the card
// moved here with it (they all still match the `cargo test b091` filter).

use crate::cards::{CardDefinition, CardEffect, CardKind, PlowFieldTrigger, PostPlayDestination};
use crate::model::Space;

/// Returns the CardDefinition for B091 鋤手助手 (Assistant Tiller).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B091".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::PlowField {
            trigger: PlowFieldTrigger::AfterWorkerSpaces {
                spaces: vec![Space::DayLaborer],
            },
            amount: 1,
            optional: true,
            once_per_game: false,
            cost: None,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use crate::card_events::dispatch_after_worker_with_previous;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_b_afterworker_simple_cards,
        verified_band_a_cards, verified_band_b_cards, verified_basic_card_set, CardEffect,
        CardKind, CardSet, CardState, PlowFieldTrigger, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Player, Space, Tile};
    use crate::pending::{PendingDecision, PendingKind, PendingResolution, Transition};
    use crate::registry::{build_default_registry, EventKind};

    use super::card_definition;

    const ID: &str = "B091";

    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B091.json"
    ));

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B091.json"
    ));

    /// Definition parity with the printed card, the spec and the test
    /// contract: occupation, no cost, no prerequisite, 0 printed points,
    /// played_area post-play, and one optional free plow after every Day
    /// Laborer use (the contract's B091-normal / B091-not-triggered /
    /// B091-decline cases).
    #[test]
    fn b091_definition_matches_the_printed_card() {
        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("B091 contract JSON");
        assert_eq!(contract["card_id"], ID);
        assert_eq!(contract["cases"][0]["id"], "B091-normal");
        assert_eq!(contract["cases"][1]["id"], "B091-not-triggered");
        assert_eq!(contract["cases"][2]["id"], "B091-decline");

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B091 spec JSON");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_worker_space");
        assert_eq!(
            effect["conditions"][0]["params"]["spaces"],
            serde_json::json!(["day_laborer"])
        );
        assert_eq!(effect["steps"][0]["operation"], "plow_field");
        assert_eq!(effect["steps"][0]["params"]["amount"], 1);
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "every_use");

        let card = card_definition();
        assert_eq!(card.id, ID);
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.use_limit, None);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            card.effects,
            vec![CardEffect::PlowField {
                trigger: PlowFieldTrigger::AfterWorkerSpaces {
                    spaces: vec![Space::DayLaborer],
                },
                amount: 1,
                optional: true,
                once_per_game: false,
                cost: None,
            }]
        );
    }

    /// The per-card wiring: build.rs collects this file exactly once into
    /// `all_per_card_definitions()`, which `verified_band_a_cards` appends so
    /// B091 keeps reaching the default registry pool (the shared route for
    /// every per-card file, band letter notwithstanding). The definition
    /// moved out of band_b.rs, so no band collector may list it anymore — a
    /// second site would be a duplicate the reachability audit rejects.
    #[test]
    fn b091_is_collected_by_the_generated_per_card_registration() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == ID)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());
        assert!(
            verified_band_a_cards().iter().any(|card| card.id == ID),
            "B091 must be collected into verified_band_a_cards"
        );
        assert!(
            !verified_b_afterworker_simple_cards()
                .iter()
                .any(|card| card.id == ID),
            "the band-B after-worker pool must not re-define B091"
        );
        assert!(
            !verified_band_b_cards().iter().any(|card| card.id == ID),
            "verified_band_b_cards chains no per-card definitions"
        );
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(ID).is_some(),
                "B091 must be dealt at {players} players"
            );
        }

        let registry = build_default_registry().expect("default registry must build");
        let card_id = registry
            .card_id(ID)
            .expect("B091 must be registered in the default registry");
        let card = registry
            .get_by_external(ID)
            .expect("B091 must stay catalogued in the default registry");
        assert_eq!(card.to_card_definition(), card_definition());
        assert!(registry
            .event_candidates(EventKind::WorkerPlaced)
            .contains(&card_id));
    }

    /// Two-player game with B091 in seat 0's hand, resolved from the same
    /// per-card chain the registry registers (the band helper this was
    /// rebuilt from looked the card up in `verified_b_afterworker_simple_cards`,
    /// which no longer defines it).
    fn b091_game() -> Game {
        let mut set = verified_basic_card_set(2).expect("verified 2-player set");
        let defn = verified_band_a_cards()
            .into_iter()
            .find(|card| card.id == ID)
            .unwrap_or_else(|| panic!("{ID} must be registered through the per-card chain"));
        set.definitions.push(defn);

        let mut hand0: Vec<String> = vec![ID.to_owned()];
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand0.len() < 7 && card.id != ID {
                hand0.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement && hand0.len() < 14 {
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
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            set,
            vec![hand0, hand1],
            0,
        )
        .expect("B091 scenario game setup")
    }

    fn field_count(game: &Game, player: usize) -> usize {
        game.public.players[player]
            .farm
            .iter()
            .filter(|cell| matches!(cell.tile, Tile::Field { .. }))
            .count()
    }

    /// `B091-normal` (accept) and `B091-not-triggered`: the definition the
    /// per-card chain hands to games is the printed one, using the Day
    /// Laborer space offers exactly one free extra plow through the shared
    /// PendingKind::PlowFields route, and a non-Day-Laborer space completes
    /// without any offer.
    #[test]
    fn b091_plows_extra_on_day_laborer_but_not_forest() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let card = set.definition(ID).expect("B091 via the per-card chain");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::PlowField {
                trigger: PlowFieldTrigger::AfterWorkerSpaces { spaces },
                amount: 1,
                optional: true,
                once_per_game: false,
                cost: None,
            } if spaces == &vec![Space::DayLaborer]
        )));

        let mut game = b091_game();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B091".into(),
            },
        })
        .expect("play B091");
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .expect("opponent takes Clay Pit");
        let tr = game
            .apply_with_decisions(Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            })
            .expect("day laborer");
        match &tr {
            Transition::Paused(p) => match &p.kind {
                PendingKind::PlowFields {
                    source_card,
                    amount,
                    ..
                } => {
                    assert_eq!(source_card, ID);
                    assert_eq!(*amount, 1);
                }
                other => panic!("expected PlowFields pending, got {other:?}"),
            },
            other => panic!("expected Paused for B091 extra plow, got {other:?}"),
        }
        game.resolve_pending_and_resume(PendingResolution::PlowFields {
            site_indices: vec![0],
        })
        .expect("resolve B091 extra plow");
        assert_eq!(field_count(&game, 0), 1);

        // A non-Day-Laborer space does not trigger the extra plow.
        let mut game = b091_game();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B091".into(),
            },
        })
        .expect("play B091");
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .expect("opponent takes Clay Pit");
        let tr = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("forest");
        assert!(matches!(tr, Transition::Completed));
        assert_eq!(field_count(&game, 0), 0);
    }

    /// Without playing B091, using the Day Laborer space offers no extra
    /// plow: the ongoing effect only applies once the occupation is played.
    #[test]
    fn b091_unplayed_day_laborer_plows_nothing() {
        let mut game = b091_game();
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .expect("opponent takes Clay Pit first");
        let tr = game
            .apply_with_decisions(Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            })
            .expect("day laborer without B091 played");
        assert!(matches!(tr, Transition::Completed));
        assert_eq!(field_count(&game, 0), 0);
    }

    /// Drive the after-worker dispatch for the card owner and return the
    /// owner plus the optional decision (rebuilt from the band suite's
    /// `b091_dispatch`; the set now comes from the per-card chain, because
    /// a dispatch set without the card can never offer its plow).
    fn b091_dispatch(
        space: Space,
        owner_food: u32,
        prepare: impl FnOnce(&mut Player),
    ) -> (Player, Option<PendingDecision>) {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut players = vec![Player::new(0, owner_food)];
        prepare(&mut players[0]);
        players[0].played_cards.push(ID.to_owned());
        let mut cards = CardState::default();
        let mut market = Vec::new();
        let mut well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let used = BTreeSet::new();
        let mut accumulations: BTreeMap<Space, u32> = BTreeMap::new();
        let animal_accumulations: BTreeMap<Space, u32> = BTreeMap::new();
        let mut budget = 64u32;
        let mut uses: BTreeMap<String, u32> = BTreeMap::new();
        let mut uses_game: BTreeMap<String, u32> = BTreeMap::new();
        let limits: BTreeMap<String, u32> = BTreeMap::new();
        let mut pending = None;
        let mut well_schedule: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        dispatch_after_worker_with_previous(
            &set,
            0,
            space,
            None,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            1,
            0,
            &used,
            &mut accumulations,
            &animal_accumulations,
            &mut budget,
            &mut uses,
            &mut uses_game,
            &limits,
            &mut pending,
            false,
            &mut well_schedule,
            None,
            None,
            None,
            0,
            vec![],
        )
        .expect("after-worker dispatch resolves");
        (players.remove(0), pending)
    }

    /// Resolves `decision` on a fresh two-player game whose player 0 owns the
    /// card, with the state hash stamped so the typed resolution accepts it.
    fn resolve_on_game(
        p: Player,
        mut decision: PendingDecision,
        resolution: PendingResolution,
    ) -> Player {
        let mut game = Game::new(Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        });
        game.public.players[0] = p;
        decision.state_hash_before = game.state_hash();
        game.pending = Some(decision);
        game.resolve_pending(resolution)
            .expect("the typed resolution applies");
        game.public.players.remove(0)
    }

    /// `B091-decline`: declining the offered free plow changes nothing: no
    /// extra field, and nothing is charged either way (the printed できる
    /// offer, spec `optional = true`).
    #[test]
    fn b091_decline_plows_nothing() {
        let (p, pending) = b091_dispatch(Space::DayLaborer, 5, |_| {});
        let decision = pending.expect("B091 offers the free plow on Day Laborer");
        let fields_before = p.fields();
        let owner = resolve_on_game(
            p,
            decision,
            PendingResolution::PlowFields {
                site_indices: vec![],
            },
        );
        assert_eq!(owner.fields(), fields_before, "no extra field");
        assert_eq!(owner.supply.food, 5, "nothing is charged either way");
    }

    /// A farm without a legal plow site offers nothing — the shared
    /// PlowField route fails closed instead of pausing on an unresolvable
    /// decision.
    #[test]
    fn b091_without_a_legal_field_site_no_offer() {
        let (p, pending) = b091_dispatch(Space::DayLaborer, 5, |player| {
            for cell in player.farm.iter_mut() {
                cell.tile = Tile::Room;
            }
        });
        assert!(pending.is_none(), "no legal plow site means no offer");
        assert_eq!(p.fields(), 0);
    }
}
