// E023 Apiary - per-card definition (Issue #3731).
// Plain line comments only: this file is pulled in via include! inside a
// generated mod block, where inner doc comments fail with E0753.
// Minor improvement, no play cost, 0 printed points, prerequisite at
// least 4 occupations (ledger row E023; spec data/bga-card-specs/E023.json
// review.status bga_checked, unresolved_fields empty; basis: Japanese BGA
// wiki page https://agricola.cloudfree.jp/?p=2730 cross-checked against
// the English card list - third-party BGA references, kept distinct from
// the 2016 rulebook in the spec notes).
// At the end of each work phase the owner MAY sow exactly 1 crop on 1
// field (optional true, frequency every_round).
// returning_home::apiary_sow_effects schedules the offer in the
// AfterReturningHome window, strictly before any harvest, one per round
// and only when a legal planting exists. Accepting runs the canonical
// sow. The headless path declines. Contract: data/bga-card-tests/E023.json.
// Reached through the build.rs per-card collector (all_per_card_definitions).
use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};

/// Returns the CardDefinition for E023 (Apiary).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E023".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: crate::cards::CardRequirement::MinimumOccupations(4),
            },
            CardEffect::ReturningHomeApiarySowOneField,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{card_set_for_game, CardEffect, CardKind, PostPlayDestination};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Crop, Game, Good, Space, Tile};
    use crate::pending::{PendingResolution, Transition};
    use crate::returning_home::{apply_returning_home_resolution, is_apiary_sow_offer};
    use serde_json::json;

    const CARD: &str = "E023";
    const SPEC: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/bga-card-specs/E023.json"));
    const CONTRACT: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/bga-card-tests/E023.json"));

    fn new_game(players: usize) -> Game {
        let set = card_set_for_game(players, true);
        let named: Vec<String> = [CARD].into_iter().filter(|id| set.definition(id).is_some()).map(str::to_owned).collect();
        let mut hands = vec![Vec::new(); players];
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let (mine, others): (Vec<_>, Vec<_>) = set.definitions.iter().filter(|card| card.kind == kind).map(|card| card.id.clone()).partition(|id| named.contains(id));
            let mut cards = mine.into_iter().chain(others);
            for hand in &mut hands { hand.extend(cards.by_ref().take(7)); }
        }
        let config = Config { players, seed: 23, additional_action_space_enabled: false };
        Game::with_cards_and_hands_with_start_player(config, set, hands, 0).expect("game setup")
    }

    fn work(game: &mut Game, space: Space, detail: Detail) -> Transition {
        game.apply_with_decisions(Action { space, detail }).unwrap_or_else(|err| panic!("{space:?}: {err}"))
    }

    fn before_last_worker(players: usize) -> Game {
        let mut game = new_game(players);
        if let Some(index) = game.cards.hands[0].iter().position(|id| id == CARD) {
            let card = game.cards.hands[0].remove(index);
            game.public.players[0].played_cards.push(card);
        } else {
            game.public.players[0].played_cards.push(CARD.to_owned());
        }
        work(&mut game, Space::Farmland, Detail::Plow { cell: 4 });
        for space in [Space::ClayPit, Space::ReedBank, Space::Forest].into_iter().take(players - 1) { work(&mut game, space, Detail::None); }
        for space in [Space::DayLaborer, Space::Fishing].into_iter().take(players - 2) { work(&mut game, space, Detail::None); }
        // Two-player quota is 4: place P0's second person too, leaving only the last worker.
        if players == 2 { work(&mut game, Space::Forest, Detail::None); }
        game.public.players[0].supply.set(Good::Grain, 1);
        assert!(matches!(game.public.players[0].farm[4].tile, Tile::Field { crop: None, remaining: 0 }));
        game
    }

    fn last_worker() -> Action { Action { space: Space::GrainSeeds, detail: Detail::None } }
    fn grain_planting(cell: usize) -> crate::engine::Plant { crate::engine::Plant { cell, crop: Crop::Grain, extra: false } }
    fn accept(cell: usize) -> PendingResolution { PendingResolution::Custom { payload: json!({ "action": "accept", "detail": grain_planting(cell) }) } }
    fn decline() -> PendingResolution { PendingResolution::Custom { payload: json!({ "action": "decline" }) } }

    fn offered(players: usize) -> Game {
        let mut game = before_last_worker(players);
        let step = game.apply_with_decisions(last_worker()).expect("last work");
        assert!(matches!(step, Transition::Paused(_)));
        let pending = game.pending().expect("the E023 offer is stored");
        assert!(is_apiary_sow_offer(pending));
        assert_eq!(pending.player, 0);
        game
    }

    fn assert_replays(game: &Game) {
        // Hand-rigged fixture (E023 pushed into played_cards, supply set): organic
        // replay from the deal-time initial state cannot reconstruct the edits
        // (replay prestate hash mismatch). Assert the canonical save path
        // preserves both hashes instead (E130 precedent).
        let saved = game.save_json().expect("save");
        let restored = serde_json::from_str::<Game>(&saved).expect("deserialize the save");
        assert_eq!(restored.state_hash(), game.state_hash());
        assert_eq!(restored.integrity_hash(), game.integrity_hash());
        assert_eq!(restored.pending(), game.pending());
        assert_eq!(restored.public.returning_home, game.public.returning_home);
    }

    fn sown_fields(game: &Game) -> usize {
        game.public.players[0].farm.iter().filter(|cell| matches!(cell.tile, Tile::Field { crop: Some(_), .. })).count()
    }

    #[test]
    fn e023_definition_matches_the_spec_and_contract() {
        let card = card_definition();
        assert_eq!(card.id, CARD);
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.use_limit, None);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(card.effects, vec![CardEffect::Prerequisite { rule: crate::cards::CardRequirement::MinimumOccupations(4) }, CardEffect::ReturningHomeApiarySowOneField]);
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E023 spec parses");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([{ "predicate": "occupation_count", "params": { "n": 4 } }]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["effects"][0]["optional"], true);
        assert_eq!(spec["effects"][0]["frequency"], "every_round");
        assert_eq!(spec["effects"][0]["steps"][0]["params"]["fields"], 1);
        assert_eq!(spec["effects"][0]["steps"][0]["params"]["exactly_one_crop"], true);
        let contract: serde_json::Value = serde_json::from_str(CONTRACT).expect("E023 contract parses");
        let ids: Vec<&str> = contract["cases"].as_array().expect("cases array").iter().map(|case| case["id"].as_str().expect("case id")).collect();
        assert_eq!(ids, vec!["E023-normal", "E023-declined"]);
    }

    #[test]
    fn e023_accept_sows_exactly_one_grain() {
        let mut game = offered(2);
        assert_eq!(game.public.round, 1);
        assert!(game.public.returning_home.workers_returned);
        assert_replays(&game);
        let used = game.public.used.clone();
        let placed = game.public.workers_placed.clone();
        let mut resolved = game.clone();
        let pending = resolved.pending.take().unwrap();
        let PendingResolution::Custom { payload } = accept(4) else { unreachable!() };
        assert_eq!(apply_returning_home_resolution(&mut resolved, &pending, &payload), Ok(()));
        assert_eq!(resolved.public.used, used);
        assert_eq!(resolved.public.workers_placed, placed);
        assert_eq!(sown_fields(&resolved), 1);
        assert_eq!(resolved.public.players[0].supply.get(Good::Grain), 0);
        let step = game.resolve_pending_and_resume(accept(4)).expect("accept");
        assert_eq!(step, Transition::Completed);
        assert_eq!(sown_fields(&game), 1);
        assert!(matches!(game.public.players[0].farm[4].tile, Tile::Field { crop: Some(Crop::Grain), .. }));
        assert_eq!(game.public.players[0].supply.get(Good::Grain), 0);
        assert_eq!(game.public.round, 2);
        assert_replays(&game);
    }

    #[test]
    fn e023_declined_sows_nothing_and_headless_declines() {
        let mut declined = offered(2);
        declined.resolve_pending_and_resume(decline()).expect("decline");
        let mut headless = before_last_worker(2);
        headless.apply(last_worker()).expect("headless");
        for game in [declined, headless] {
            assert!(game.pending().is_none());
            assert_eq!(game.public.round, 2);
            assert_eq!(sown_fields(&game), 0);
            assert_eq!(game.public.players[0].supply.get(Good::Grain), 1);
            assert_replays(&game);
        }
    }

    #[test]
    fn e023_is_not_offered_without_a_candidate() {
        let mut no_grain = before_last_worker(2);
        no_grain.public.players[0].supply.set(Good::Grain, 0);
        no_grain.public.players[0].supply.set(Good::Vegetable, 0);
        let mut no_field = before_last_worker(2);
        for cell in &mut no_field.public.players[0].farm {
            if matches!(cell.tile, Tile::Field { crop: None, remaining: 0 }) { cell.tile = Tile::Field { crop: Some(Crop::Grain), remaining: 1 }; }
        }
        for mut game in [no_grain, no_field] {
            let step = game.apply_with_decisions(last_worker()).expect("last work");
            assert_eq!(step, Transition::Completed);
            assert_eq!(game.public.round, 2);
        }
    }

    #[test]
    fn e023_rejects_an_unoffered_planting_without_charging() {
        let mut game = offered(2);
        let before = game.state_hash();
        let no_detail = PendingResolution::Custom { payload: json!({ "action": "accept" }) };
        for answer in [accept(0), accept(99), accept(5), no_detail] {
            assert!(game.resolve_pending_and_resume(answer).is_err());
            assert_eq!(game.state_hash(), before);
            assert!(game.pending().is_some_and(is_apiary_sow_offer));
        }
        assert_eq!(game.public.players[0].supply.get(Good::Grain), 1);
    }

    #[test]
    fn e023_sows_before_the_harvest_feeds_the_family() {
        let mut game = offered(2);
        for round in 2..=4 {
            game.resolve_pending_and_resume(decline()).expect("decline");
            assert_eq!(game.public.round, round);
            for space in [Space::Forest, Space::ClayPit, Space::ReedBank] { work(&mut game, space, Detail::None); }
            if round < 4 {
                game.apply_with_decisions(last_worker()).expect("last work");
                assert!(game.pending().is_some_and(is_apiary_sow_offer));
            }
        }
        game.apply_with_decisions(last_worker()).expect("last work");
        assert!(game.pending().is_some_and(is_apiary_sow_offer));
        assert_eq!(game.public.round, 4);
        assert_eq!(game.public.players[0].begging, 0);
        assert_replays(&game);
        let mut declined = game.clone();
        declined.resolve_pending_and_resume(decline()).expect("decline");
        game.resolve_pending_and_resume(accept(4)).expect("accept");
        for finished in [&declined, &game] { assert_eq!(finished.public.round, 5); assert_replays(finished); }
        assert_eq!(game.public.players[0].farm_fields(), 1, "fields={:?} card_fields_len={}", game.public.players[0].farm.iter().enumerate().filter(|(_,c)| matches!(c.tile, Tile::Field{..})).map(|(i,_)| i).collect::<Vec<_>>(), game.public.players[0].card_fields.len());
        assert!(matches!(game.public.players[0].farm[4].tile, Tile::Field { crop: Some(Crop::Grain), .. }));
        // Pre-harvest sow: a field sown in this work phase is not harvested
        // in the same phase (remaining stays at the standard stack 2), so
        // feeding settles identically to the decline branch; the sown field
        // itself is the observable difference.
        let remaining = match game.public.players[0].farm[4].tile { Tile::Field { remaining, .. } => remaining, _ => unreachable!() };
        assert_eq!(remaining, 2);
        assert_eq!(game.public.players[0].begging, declined.public.players[0].begging);
    }
}
