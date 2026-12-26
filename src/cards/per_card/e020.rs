// E020 - per-card definition (Issue #3730).
// Plain line comments only: this file is pulled in via include! inside a generated mod block.
//
// Printed text (ledger data/bga-card-base-ledger.csv row E020 card_text, authoritative):
//   At the end of each work phase, if your people are on both the Grain Seeds
//   and Vegetable Seeds action spaces, you may plow 1 field.
// Identity: minor improvement, cost 1 wood, 0 points, no prerequisite, played area.
// The condition is the OWNER personally on both spaces (spec data/bga-card-specs/E020.json).
// Scheduling rides the returning-home machinery as a fee-0 PaidFarmlandUse offer
// in the AfterReturningHome window (the D018 window, before the harvest): the
// headless path declines, accepting runs the ordinary Farmland action without
// placing a worker. Tests: data/bga-card-tests/E020.json (normal/partial).
// Sources: ledger card_text; spec bga.references third-party BGA wiki
// https://agricola.cloudfree.jp/?p=2733 and English list (checked 2026-11-14 in spec).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::{Good, Space};

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E020".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![CardEffect::ReturningHomeFreeFarmlandUseIfOwnerBothSpacesOccupied {
            first: Space::GrainSeeds,
            second: Space::VegetableSeeds,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{card_set_for_game, CardEffect, CardKind, PostPlayDestination};
    use crate::engine::action_grant_tests::{draft, take};
    use crate::engine::{Action, Detail};
    use crate::model::{Game, Good, Space, Tile};
    use crate::pending::{PendingResolution, Transition};
    use crate::returning_home::is_paid_farmland_offer;
    use serde_json::json;

    const CARD: &str = "E020";

    fn definition_and_pool() {
        let card = card_definition();
        assert_eq!(card.id, CARD);
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(card.effects, vec![CardEffect::ReturningHomeFreeFarmlandUseIfOwnerBothSpacesOccupied { first: Space::GrainSeeds, second: Space::VegetableSeeds }]);
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let found = set.definition(CARD).expect("E020 joins pool");
            assert_eq!(found.effects, card.effects);
        }
    }

    fn play(game: &mut Game) {
        game.apply(Action { space: Space::MeetingPlace, detail: Detail::PlayMinor { card_id: CARD.to_owned() } }).unwrap();
        assert!(game.public.players[0].played_cards.iter().any(|id| id == CARD));
    }

    fn accept(cell: usize) -> PendingResolution {
        PendingResolution::Custom { payload: json!({ "action": "accept", "detail": Detail::Plow { cell } }) }
    }
    fn decline() -> PendingResolution {
        PendingResolution::Custom { payload: json!({ "action": "decline" }) }
    }

    #[test]
    fn e020_definition() { definition_and_pool(); }

    #[test]
    fn e020_normal_both_seed_spaces_offer_and_plow() {
        let mut game = draft(CARD, 2);
        game.public.players[0].supply.set(Good::Wood, 5);
        play(&mut game);
        // seat1 filler then seat0 takes GrainSeeds; seat1 filler; seat0 takes VegetableSeeds as second worker
        take(&mut game, Space::Fishing);
        take(&mut game, Space::GrainSeeds);
        take(&mut game, Space::Forest);
        // now seat0 second worker
        let action = Action { space: Space::VegetableSeeds, detail: Detail::None };
        let step = game.apply_with_decisions(action).expect("last work");
        assert!(matches!(step, Transition::Paused(_)), "E020 must pause: {:?}", step);
        let pending = game.pending().expect("pending");
        assert!(is_paid_farmland_offer(pending));
        assert_eq!(pending.player, 0);
        let step = game.resolve_pending_and_resume(accept(4)).expect("accept plow");
        assert_eq!(step, Transition::Completed);
        assert!(matches!(game.public.players[0].farm[4].tile, Tile::Field { .. }));
        let loaded = Game::load_json(&game.save_json().expect("save")).expect("load");
        assert_eq!(loaded.state_hash(), game.state_hash());
    }

    #[test]
    fn e020_partial_only_one_seed_space_never_offers() {
        let mut game = draft(CARD, 2);
        game.public.players[0].supply.set(Good::Wood, 5);
        play(&mut game);
        take(&mut game, Space::Fishing);
        take(&mut game, Space::GrainSeeds);
        take(&mut game, Space::Forest);
        let step = game.apply_with_decisions(Action { space: Space::ReedBank, detail: Detail::None });
        assert!(matches!(step, Ok(Transition::Completed)));
        assert!(game.pending().is_none());
        assert_eq!(game.public.players[0].farm_fields(), 0);
    }

    #[test]
    fn e020_other_player_both_spaces_does_not_trigger_owner() {
        let mut game = draft(CARD, 2);
        game.public.players[0].supply.set(Good::Wood, 5);
        play(&mut game);
        take(&mut game, Space::GrainSeeds);
        take(&mut game, Space::Fishing);
        take(&mut game, Space::VegetableSeeds);
        let step = game.apply_with_decisions(Action { space: Space::Forest, detail: Detail::None });
        assert!(matches!(step, Ok(Transition::Completed)));
        assert!(game.pending().is_none());
        assert_eq!(game.public.players[0].farm_fields(), 0);
    }

    #[test]
    fn e020_decline_and_headless_keep_field_unplowed() {
        let mut game = draft(CARD, 2);
        game.public.players[0].supply.set(Good::Wood, 5);
        play(&mut game);
        take(&mut game, Space::Fishing);
        take(&mut game, Space::GrainSeeds);
        take(&mut game, Space::Forest);
        game.apply_with_decisions(Action { space: Space::VegetableSeeds, detail: Detail::None }).expect("last");
        assert!(game.pending().is_some_and(is_paid_farmland_offer));
        game.resolve_pending_and_resume(decline()).expect("decline");
        assert_eq!(game.public.players[0].farm_fields(), 0);
        let mut headless = draft(CARD, 2);
        headless.public.players[0].supply.set(Good::Wood, 5);
        play(&mut headless);
        take(&mut headless, Space::Fishing);
        take(&mut headless, Space::GrainSeeds);
        take(&mut headless, Space::Forest);
        headless.apply(Action { space: Space::VegetableSeeds, detail: Detail::None }).expect("headless last");
        assert!(headless.pending().is_none());
        assert_eq!(headless.public.players[0].farm_fields(), 0);
    }
}
