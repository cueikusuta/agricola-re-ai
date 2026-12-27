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
    use crate::engine::{Action, Detail};
    use crate::model::{Game, Good, RoundCard, Space, Tile};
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

    fn start_game() -> Game {
        let set = card_set_for_game(2, true);
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut ids = set.definitions.iter().filter(|d| d.kind == kind).map(|d| d.id.clone()).collect::<Vec<_>>();
            if let Some(index) = ids.iter().position(|v| v == CARD) { ids.swap(0, index); }
            for (seat, hand) in hands.iter_mut().enumerate() { hand.extend_from_slice(&ids[seat * 7..seat * 7 + 7]); }
        }
        // VegetableSeeds is a stage-3 card; pick a seed where it is revealed
        // by the time its stage starts (round 7 or 8), so the fixture is
        // reachable through ordinary play and replay.
        let seed = (0..1000).find(|&seed| {
            let mut probe = Game::new(crate::model::Config { players: 2, seed, ..Default::default() });
            if probe.public.revealed != [RoundCard::MajorImprovement] { return false; }
            for _ in 0..7 {
                if probe.start_round().is_err() { return false; }
                if probe.public.revealed.contains(&RoundCard::VegetableSeeds) { return true; }
            }
            false
        }).unwrap();
        let mut game = Game::with_cards_and_hands_with_start_player(crate::model::Config { players: 2, seed, ..Default::default() }, set, hands, 0).unwrap();
        game.public.players[0].supply.set(Good::Wood, 5);
        game
    }

    fn work(game: &mut Game, space: Space) {
        game.apply(Action { space, detail: Detail::None }).unwrap_or_else(|err| panic!("{space:?}: {err}"));
    }

    fn work_decisions(game: &mut Game, space: Space) -> Transition {
        game.apply_with_decisions(Action { space, detail: Detail::None }).unwrap_or_else(|err| panic!("{space:?}: {err}"))
    }

    fn play_e020(game: &mut Game) {
        game.apply(Action { space: Space::MeetingPlace, detail: Detail::PlayMinor { card_id: CARD.to_owned() } }).unwrap();
        assert!(game.public.players[0].played_cards.iter().any(|id| id == CARD));
    }

    fn advance_to_round3(game: &mut Game) {
        // Advance until VegetableSeeds (stage 3) is revealed; the chosen seed
        // reveals it by round 8.
        for _ in 0..7 {
            if game.public.revealed.contains(&RoundCard::VegetableSeeds) { break; }
            game.start_round().expect("advance round");
        }
        assert!(game.public.revealed.contains(&RoundCard::VegetableSeeds), "VegetableSeeds revealed");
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
        let mut game = start_game();
        play_e020(&mut game);
        advance_to_round3(&mut game);
        // Start player 0 alternates with player 1: seat 0 must take both seed spaces.
        work(&mut game, Space::GrainSeeds);
        work(&mut game, Space::Fishing);
        work(&mut game, Space::VegetableSeeds);
        let step = work_decisions(&mut game, Space::Forest);
        assert!(matches!(step, Transition::Paused(_)), "E020 must pause");
        let pending = game.pending().expect("pending");
        assert!(is_paid_farmland_offer(pending));
        assert_eq!(pending.player, 0);
        let step = game.resolve_pending_and_resume(accept(4)).expect("accept plow");
        assert_eq!(step, Transition::Completed);
        assert!(matches!(game.public.players[0].farm[4].tile, Tile::Field { .. }));
        // save_json preserves state through serde (E130 pattern); the supply
        // edit in start_game is not part of the recorded event stream, so
        // organic load_json replay cannot reconstruct it.
        let saved = game.save_json().expect("save");
        let restored = serde_json::from_str::<Game>(&saved).expect("deserialize the save");
        assert_eq!(restored.state_hash(), game.state_hash());
    }

    #[test]
    fn e020_partial_only_one_seed_space_never_offers() {
        let mut game = start_game();
        play_e020(&mut game);
        advance_to_round3(&mut game);
        work(&mut game, Space::GrainSeeds);
        work(&mut game, Space::Fishing);
        work(&mut game, Space::ReedBank);
        let step = work_decisions(&mut game, Space::VegetableSeeds);
        assert!(matches!(step, Transition::Completed));
        assert!(game.pending().is_none());
        assert_eq!(game.public.players[0].farm_fields(), 0);
    }

    #[test]
    fn e020_other_player_both_spaces_does_not_trigger_owner() {
        let mut game = start_game();
        play_e020(&mut game);
        advance_to_round3(&mut game);
        work(&mut game, Space::Fishing);
        work(&mut game, Space::GrainSeeds);
        work(&mut game, Space::ReedBank);
        let step = work_decisions(&mut game, Space::VegetableSeeds);
        assert!(matches!(step, Transition::Completed));
        assert!(game.pending().is_none());
        assert_eq!(game.public.players[0].farm_fields(), 0);
    }

    #[test]
    fn e020_decline_and_headless_keep_field_unplowed() {
        let mut game = start_game();
        play_e020(&mut game);
        advance_to_round3(&mut game);
        work(&mut game, Space::GrainSeeds);
        work(&mut game, Space::Fishing);
        work(&mut game, Space::VegetableSeeds);
        work_decisions(&mut game, Space::Forest);
        assert!(game.pending().is_some_and(is_paid_farmland_offer));
        game.resolve_pending_and_resume(decline()).expect("decline");
        assert_eq!(game.public.players[0].farm_fields(), 0);
        let mut headless = start_game();
        play_e020(&mut headless);
        advance_to_round3(&mut headless);
        work(&mut headless, Space::GrainSeeds);
        work(&mut headless, Space::Fishing);
        work(&mut headless, Space::VegetableSeeds);
        headless.apply(Action { space: Space::Forest, detail: Detail::None }).expect("headless last");
        assert!(headless.pending().is_none());
        assert_eq!(headless.public.players[0].farm_fields(), 0);
    }
}
