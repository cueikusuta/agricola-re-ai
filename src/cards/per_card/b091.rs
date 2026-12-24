// B091 鋤手助手 (Assistant Tiller) - per-card definition (Issue #3123).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source): 「日雇い労働者」のアクションスペースを使うたびに、追加で畑を1つ耕す
// ことができる。
// (Each time you use the Day Laborer action space, you may additionally plow
// 1 field.)
//
// Cost: none (ledger cost `none`, spec play.cost []), no prerequisite
// (ledger prerequisite `none`, spec prerequisites []), 0 printed points.
// `post_play.destination` is `played_area` (Issue #715: only the per-deck
// cards 001-009 pass left, so this card stays in front of its owner).
//
// The whole effect uses existing vocabulary, so no new CardEffect variant or
// dispatcher change is needed: `CardEffect::PlowField` with
// `PlowFieldTrigger::AfterWorkerSpaces { spaces: vec![Space::DayLaborer] }`
// rides the shared extra-plow route (same family as A091/B090/C020). The
// after-worker scan for Day Laborer opens a `PendingKind::PlowFields`
// decision for the owner; `optional: true` keeps the printed 「できる」
// wording (resolving with empty `site_indices` declines and changes
// nothing), `cost: None` makes the offered field free, `amount: 1` is the
// single additional plow, and `once_per_game: false` matches the spec
// `frequency: every_use` (every use offers again). A farm without a legal
// plow site never opens the decision.
// Spec: data/bga-card-specs/B091.json (`after_worker_space` +
// `worker_space_used(day_laborer)` -> optional `plow_field` amount 1,
// `bga_checked`, no unresolved fields). Test contract:
// data/bga-card-tests/B091.json (B091-normal / B091-not-triggered /
// B091-decline).
//
// Registered through build.rs's per-card collector: `verified_band_a_cards`
// appends `all_per_card_definitions()`, so B091 joins the default registry
// pool without a band-file definition. This file replaces the former
// literal in `verified_b_afterworker_simple_cards` (removed here so the id
// keeps exactly one definition site).

use crate::cards::{
    CardDefinition, CardEffect, CardKind, PlowFieldTrigger, PostPlayDestination,
};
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
    use std::collections::BTreeMap;

    use crate::card_events::dispatch_after_worker_with_previous;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_a_cards, verified_basic_card_set,
        CardEffect, CardKind, CardSet, PostPlayDestination, PlowFieldTrigger,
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

    /// Definition parity with the printed card and the spec/test contract:
    /// occupation, no cost, 0 printed points, no prerequisite, one optional
    /// free plow after each Day Laborer use, played_area post-play
    /// destination.
    #[test]
    fn b091_definition_matches_the_printed_card() {
        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("B091 contract JSON");
        assert_eq!(contract["card_id"], ID);
        assert_eq!(contract["cases"][0]["id"], "B091-normal");
        assert_eq!(contract["cases"][1]["id"], "B091-not-triggered");
        assert_eq!(contract["cases"][2]["id"], "B091-decline");

        let card = card_definition();
        assert_eq!(card.id, ID);
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty(), "the printed card costs nothing");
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
    /// B091 is dealt in registry games (no band-file definition), and the
    /// default registry indexes its worker-placement event.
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

    /// Two-player game with B091 in seat 0's hand (7 occupations + 7
    /// minors per seat), seat 0 starting the round.
    fn b091_test_game() -> Game {
        let mut set = verified_basic_card_set(2).expect("verified 2-player set");
        let b091 = verified_band_a_cards()
            .into_iter()
            .find(|c| c.id == ID)
            .expect("B091 must be collected into verified_band_a_cards");
        set.definitions.push(b091);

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
        .expect("B091 test game setup")
    }

    fn field_count(game: &Game, player: usize) -> usize {
        game.public.players[player]
            .farm
            .iter()
            .filter(|c| matches!(c.tile, Tile::Field { .. }))
            .count()
    }

    /// `B091-normal`: using the Day Laborer space after B091 is in play
    /// pauses with the shared PlowFields decision (source B091, amount 1),
    /// and accepting plows exactly one additional field.
    #[test]
    fn b091_normal_offers_one_extra_plow_on_day_laborer() {
        let mut game = b091_test_game();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: ID.into(),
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
                    cost,
                    ..
                } => {
                    assert_eq!(source_card, ID);
                    assert_eq!(*amount, 1);
                    assert_eq!(*cost, None, "the printed extra field is free");
                }
                other => panic!("expected PlowFields pending, got {other:?}"),
            },
            other => panic!("expected Paused for B091 extra plow, got {other:?}"),
        }
        game.resolve_pending_and_resume(PendingResolution::PlowFields {
            site_indices: vec![0],
        })
        .expect("resolve B091 extra plow");
        assert_eq!(
            field_count(&game, 0),
            1,
            "accepting plows one additional field"
        );
    }

    /// `B091-not-triggered`: a non-Day-Laborer space never opens the
    /// decision and plows nothing.
    #[test]
    fn b091_not_triggered_by_a_non_day_laborer_space() {
        let mut game = b091_test_game();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: ID.into(),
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
        assert!(
            matches!(tr, Transition::Completed),
            "only Day Laborer triggers B091, got {tr:?}"
        );
        assert_eq!(field_count(&game, 0), 0);
    }

    /// Drives the after-worker dispatch with B091 in the owner's play area
    /// and returns the owner plus the optional PlowFields decision (if any).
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
        let mut cards = crate::cards::CardState::default();
        let mut market = Vec::new();
        let mut well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let used = std::collections::BTreeSet::new();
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

    /// `B091-decline`: declining the offered free plow changes nothing —
    /// no extra field and nothing charged either way.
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

    /// A farm without a legal plow site offers nothing.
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
