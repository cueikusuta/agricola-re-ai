// B019 突き鋤 (Moldboard Plow) - per-card definition (Issue #2760).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Authoritative text (ledger `data/bga-card-base-ledger.csv`, row B019,
// `card_text`): 「このカードの上に畑タイルを2枚置く。ゲーム中に2回、「農地」
// のアクションスペースを使うときに、追加でここから畑を1つだけ置くことができる。」
// Own-words summary: minor improvement, cost 2 wood, prerequisite 1 occupation,
// 0 printed points. On play, place 2 field tiles on this card; twice in the
// game, when using the Farmland action space, the owner may place 1 extra
// field from those tiles (only on a legal site, and only consuming a tile
// when accepted).
//
// The extra-plow vocabulary (`CardEffect::AfterWorkerPlowExtraFromCard` +
// `PendingKind::PlowFields { source_card: "B019" }` +
// `consume_b019_field_tile`) already landed on main through
// `src/cards/counter_cards.rs` and `src/model/pending_resume.rs`. This file
// moves the canonical card definition into the 1-card-1-file layout while
// preserving every existing behavioural test; no new engine vocabulary is
// introduced. build.rs collects this file into all_per_card_definitions(),
// and verified_band_a_cards() chains every non-C per-card definition, so
// the default registry receives B019 exactly once. The band-B counter-card
// literal was removed in this change (a second `id: "B019"` literal would
// be a duplicate definition site rejected by the reachability audit).
// Spec: data/bga-card-specs/B019.json; contract cases:
// data/bga-card-tests/B019.json.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::{Good, Space};

/// Returns the CardDefinition for B019 突き鋤 (Moldboard Plow).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B019".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 2)],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: crate::cards::CardRequirement::MinimumOccupations(1),
            },
            CardEffect::OnPlayPlaceFieldTilesOnCard { amount: 2 },
            CardEffect::AfterWorkerPlowExtraFromCard {
                space: Space::Farmland,
                max: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_events::dispatch_after_worker_with_board_context_and_accumulations;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_a_cards,
        verified_band_b_counter_cards, CardEffect, CardKind, CardRequirement,
        PostPlayDestination,
    };
    use crate::model::{Config, Game, Good, Space, Tile};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    const CARD: &str = "B019";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B019.json"
    ));

    #[test]
    fn b019_definition_matches_ledger_and_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 2)]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1),
                },
                CardEffect::OnPlayPlaceFieldTilesOnCard { amount: 2 },
                CardEffect::AfterWorkerPlowExtraFromCard {
                    space: Space::Farmland,
                    max: 1,
                },
            ]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B019 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["cost"], serde_json::json!([{"good": "wood", "amount": 2}]));
        assert_eq!(
            spec["play"]["prerequisites"],
            serde_json::json!([{"predicate": "occupation_count", "params": {"n": 1}}])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
    }

    #[test]
    fn b019_is_registered_exactly_once() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        assert_eq!(
            verified_band_b_counter_cards()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            0,
            "band-B counter pool must drop B019 to avoid a duplicate definition site"
        );
        assert_eq!(
            verified_band_a_cards()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "band-A per-card chain carries B019 into the default registry"
        );
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set.definition(CARD).expect("B019 in game card set");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.effects, card_definition().effects);
        }
    }

    fn dispatch_after_worker(
        game: &mut Game,
        player: usize,
        space: Space,
        worker_ordinal: u8,
    ) -> Transition {
        let previous = game.public.players[player].clone();
        let player_count = game.public.players.len();
        dispatch_after_worker_with_board_context_and_accumulations(
            &game.card_set,
            player,
            space,
            None,
            &mut game.cards,
            &mut game.public.players,
            &mut game.public.card_accumulations,
            &mut game.public.improvement_market,
            &mut game.delayed_well,
            game.public.round,
            game.public.start_player,
            &game.public.used,
            &[],
            player_count,
            false,
            &mut game.public.accumulations,
            &game.public.animal_accumulations,
            &mut game.event_budget,
            &mut game.public.card_uses,
            &mut game.public.card_uses_game,
            &game.card_use_limits,
            &mut game.pending,
            false,
            &mut game.public.well_food_schedule,
            Some(previous),
            None,
            None,
            worker_ordinal,
            false,
            game.public.revealed.clone(),
            &mut crate::card_stack::CardStackRegistry::new(),
        )
        .expect("after-worker dispatch")
    }

    #[test]
    fn b019_real_saved_field_tiles_must_match_logged_replay() {
        use crate::engine::{Action, Detail};

        let set = card_set_for_game(2, true);
        let featured = [CARD, "A111"];
        assert!(featured.iter().all(|id| set.definition(id).is_some()));
        let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut deck = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
            for (seat, hand) in hands.iter_mut().enumerate() {
                hand.extend(
                    deck.by_ref()
                        .take(if seat == 0 { 6 } else { 7 })
                        .map(|card| card.id.clone()),
                );
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 2760,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        let work = |game: &mut Game, seat, space, detail| {
            assert_eq!(game.public.active_player, seat);
            game.apply(Action { space, detail }).unwrap();
        };
        work(
            &mut game,
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "A111".into(),
            },
        );
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::ClayPit, Detail::None);
        assert_eq!(game.public.round, 2);
        let wood_before = game.public.players[0].supply.wood;
        work(
            &mut game,
            0,
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: CARD.into(),
            },
        );
        assert_eq!(game.public.players[0].supply.wood, wood_before - 2);
        assert_eq!(game.public.card_accumulations[&0][CARD][&Good::Food], 2);
        assert_eq!(
            Game::load_json(&game.save_json().unwrap()).unwrap().public,
            game.public
        );

        let mut forged = game.clone();
        *forged
            .public
            .card_accumulations
            .get_mut(&0)
            .unwrap()
            .get_mut(CARD)
            .unwrap()
            .get_mut(&Good::Food)
            .unwrap() = 3;
        assert_eq!(forged.state_hash(), game.state_hash());
        assert_ne!(forged.integrity_hash(), game.integrity_hash());
        let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
        assert!(error.contains("saved B019 field tiles"), "{error}");
    }

    #[test]
    fn b019_extra_plow_consumes_one_tile_only_on_legal_acceptance() {
        let set = card_set_for_game(2, true);
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 2760,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("game builds");
        let owner = 0;
        game.public.players[owner].played_cards.push(CARD.to_owned());
        game.public
            .card_accumulations
            .entry(owner)
            .or_default()
            .entry(CARD.to_owned())
            .or_default()
            .insert(Good::Food, 2);

        // Farmland offers exactly one extra field from the card's tiles.
        dispatch_after_worker(&mut game, owner, Space::Farmland, 1);
        let pending = game.pending().expect("B019 extra plow offer");
        assert!(matches!(&pending.kind, PendingKind::PlowFields {
            source_card,
            valid_sites,
            amount: 1,
            trigger_space: Space::Farmland,
            ..
        } if source_card == CARD && !valid_sites.is_empty()));
        let site = match &pending.kind {
            PendingKind::PlowFields { valid_sites, .. } => valid_sites[0],
            _ => unreachable!(),
        };
        let tiles_before = game.public.card_accumulations[&owner][CARD][&Good::Food];
        // The dispatcher leaves state_hash_before empty; the engine stamps it
        // when the pause is committed (same pattern as b091's per-card tests).
        game.pending.as_mut().expect("B019 decision").state_hash_before = game.state_hash();
        game.resolve_pending_and_resume(PendingResolution::PlowFields {
            site_indices: vec![0],
        })
        .expect("accept B019 extra plow");
        assert_eq!(
            game.public.players[owner].farm[site].tile,
            Tile::Field {
                crop: None,
                remaining: 0,
            }
        );
        assert_eq!(
            game.public.card_accumulations[&owner][CARD][&Good::Food],
            tiles_before - 1,
            "only the accepted placement consumes one field tile"
        );

        // A non-Farmland space never offers the extra plow.
        dispatch_after_worker(&mut game, owner, Space::ClayPit, 1);
        assert!(game.pending().is_none());
        assert_eq!(
            game.public.card_accumulations[&owner][CARD][&Good::Food],
            tiles_before - 1
        );
    }
}
