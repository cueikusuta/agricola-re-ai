// D018 蒸気鋤 (Steam Plow) - per-card definition (波1a, Issue #3041).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;
use std::collections::BTreeMap;

/// Returns the CardDefinition for D018 蒸気鋤 (Steam Plow).
///
/// Minor improvement, cost 1 wood and 1 food, no prerequisite, 1 printed
/// point (ledger `data/bga-card-base-ledger.csv` row D018, the source of
/// truth). Immediately after each returning-home phase, before a harvest, the
/// owner may pay 2 wood and 1 food once to use the Farmland action space
/// without placing a person. The once-per-round limit is the ruling recorded
/// in `docs/rule-decisions.md` (Issue #1238).
///
/// `returning_home::paid_farmland_effects` schedules the offer. Accepting runs
/// the ordinary Farmland action, so its site rules apply, without marking the
/// space used or placing a worker. The headless path declines.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D018".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1), (Good::Food, 1)],
        points: 1,
        effects: vec![CardEffect::ReturningHomePaidFarmlandUse {
            cost: BTreeMap::from([(Good::Wood, 2), (Good::Food, 1)]),
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{card_set_for_game, CardEffect, CardKind, PostPlayDestination};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Space, Tile};
    use crate::pending::{PendingResolution, Transition};
    use crate::returning_home::{
        apply_returning_home_resolution, farmland_plow_options, is_night_school_offer,
        is_paid_farmland_offer,
    };
    use serde_json::json;
    use std::collections::BTreeMap;

    const CARD: &str = "D018";

    /// A real game in which seat 0 starts and holds D018, A152 and E017 when
    /// the player count allows them.
    fn new_game(players: usize) -> Game {
        let set = card_set_for_game(players, true);
        let named: Vec<String> = ["D018", "A152", "E017"]
            .into_iter()
            .filter(|id| set.definition(id).is_some())
            .map(str::to_owned)
            .collect();
        let mut hands = vec![Vec::new(); players];
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let (mine, others): (Vec<_>, Vec<_>) = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind)
                .map(|card| card.id.clone())
                .partition(|id| named.contains(id));
            let mut cards = mine.into_iter().chain(others);
            for hand in &mut hands {
                hand.extend(cards.by_ref().take(7));
            }
        }
        let config = Config {
            players,
            seed: 18,
            additional_action_space_enabled: false,
        };
        Game::with_cards_and_hands_with_start_player(config, set, hands, 0).expect("game setup")
    }

    fn work(game: &mut Game, space: Space, detail: Detail) -> Transition {
        game.apply_with_decisions(Action { space, detail })
            .unwrap_or_else(|err| panic!("{space:?}: {err}"))
    }

    /// Play D018 in round 1 and place every person but the last one. The
    /// owner is left with exactly 2 wood and 1 food.
    fn before_last_worker(players: usize) -> Game {
        let mut game = new_game(players);
        work(&mut game, Space::Forest, Detail::None);
        let first = [
            (Space::ClayPit, Detail::None),
            (Space::ReedBank, Detail::None),
            (Space::Farmland, Detail::Plow { cell: 4 }),
        ];
        for (space, detail) in first.into_iter().take(players - 1) {
            work(&mut game, space, detail);
        }
        let card_id = CARD.to_owned();
        let play = Detail::PlayMinor { card_id };
        work(&mut game, Space::MeetingPlace, play);
        for space in [Space::DayLaborer, Space::Fishing]
            .into_iter()
            .take(players - 2)
        {
            work(&mut game, space, Detail::None);
        }
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 2);
        assert_eq!(game.public.players[0].supply.get(Good::Food), 1);
        game
    }

    fn last_worker() -> Action {
        Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        }
    }

    fn offered(players: usize) -> Game {
        let mut game = before_last_worker(players);
        let step = game.apply_with_decisions(last_worker()).expect("last work");
        assert!(matches!(step, Transition::Paused(_)));
        let pending = game.pending().expect("the D018 offer is stored");
        assert!(is_paid_farmland_offer(pending));
        assert_eq!(pending.player, 0);
        game
    }

    fn accept(cell: usize) -> PendingResolution {
        let detail = Detail::Plow { cell };
        PendingResolution::Custom {
            payload: json!({ "action": "accept", "detail": detail }),
        }
    }

    fn decline() -> PendingResolution {
        PendingResolution::Custom {
            payload: json!({ "action": "decline" }),
        }
    }

    /// Two-player game paused at the D018 offer of round 4, the first harvest
    /// round, after declining rounds 1 to 3.
    fn before_first_harvest() -> Game {
        let mut game = offered(2);
        for round in 2..=4 {
            game.resolve_pending_and_resume(decline()).expect("decline");
            assert_eq!(game.public.round, round);
            for space in [Space::Forest, Space::ClayPit, Space::ReedBank] {
                work(&mut game, space, Detail::None);
            }
            if round < 4 {
                game.apply_with_decisions(last_worker()).expect("last work");
                assert!(game.pending().is_some_and(is_paid_farmland_offer));
            }
        }
        game
    }

    fn assert_replays(game: &Game) {
        let loaded = Game::load_json(&game.save_json().expect("save")).expect("load");
        assert_eq!(loaded.state_hash(), game.state_hash());
        assert_eq!(loaded.pending(), game.pending());
        assert_eq!(loaded.public.returning_home, game.public.returning_home);
    }

    #[test]
    fn d018_definition_matches_the_ledger_and_joins_every_player_count() {
        let card = card_definition();
        assert_eq!(card.id, CARD);
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1), (Good::Food, 1)]);
        assert_eq!(card.points, 1);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            card.effects,
            vec![CardEffect::ReturningHomePaidFarmlandUse {
                cost: BTreeMap::from([(Good::Wood, 2), (Good::Food, 1)]),
            }]
        );
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let found = set.definition(CARD).expect("D018 joins the pool");
            assert_eq!(found.effects, card.effects);
            assert_eq!(found.cost, card.cost);
        }
    }

    #[test]
    fn d018_accept_plows_without_a_person_at_every_player_count() {
        for players in 2..=4 {
            let mut game = offered(players);
            assert_eq!(game.public.round, 1, "offered before the round advances");
            assert!(game.public.returning_home.workers_returned);
            assert_replays(&game);
            let used = game.public.used.clone();
            let placed = game.public.workers_placed.clone();

            // Resolve the operation alone to see the board before round 2.
            let mut resolved = game.clone();
            let pending = resolved.pending.take().unwrap();
            let PendingResolution::Custom { payload } = accept(4) else {
                unreachable!()
            };
            let used_farmland = apply_returning_home_resolution(&mut resolved, &pending, &payload);
            assert_eq!(used_farmland, Ok(()));
            assert_eq!(resolved.public.used, used);
            assert_eq!(resolved.public.workers_placed, placed);

            let step = game.resolve_pending_and_resume(accept(4)).expect("accept");
            assert_eq!(step, Transition::Completed);
            let owner = &game.public.players[0];
            assert!(matches!(owner.farm[4].tile, Tile::Field { .. }));
            assert_eq!(owner.supply.get(Good::Wood), 0);
            assert_eq!(owner.supply.get(Good::Food), 0);
            assert_eq!(game.public.round, 2, "offered only once");
            assert_replays(&game);
        }
    }

    #[test]
    fn d018_decline_and_headless_play_keep_the_goods() {
        let mut declined = offered(2);
        declined
            .resolve_pending_and_resume(decline())
            .expect("decline");
        let mut headless = before_last_worker(2);
        headless.apply(last_worker()).expect("headless");
        for game in [declined, headless] {
            assert!(game.pending().is_none());
            assert_eq!(game.public.round, 2);
            assert_eq!(game.public.players[0].farm_fields(), 0);
            assert_eq!(game.public.players[0].supply.get(Good::Wood), 2);
            assert_eq!(game.public.players[0].supply.get(Good::Food), 1);
            assert_replays(&game);
        }
    }

    #[test]
    fn d018_is_not_offered_without_the_cost_or_a_free_site() {
        let mut no_wood = before_last_worker(2);
        no_wood.public.players[0].supply.set(Good::Wood, 1);
        let mut no_food = before_last_worker(2);
        no_food.public.players[0].supply.set(Good::Food, 0);
        let mut no_site = before_last_worker(2);
        for cell in &mut no_site.public.players[0].farm {
            if matches!(cell.tile, Tile::Empty) {
                cell.tile = Tile::Field {
                    crop: None,
                    remaining: 0,
                };
            }
        }
        for mut game in [no_wood, no_food, no_site] {
            let step = game.apply_with_decisions(last_worker()).expect("last work");
            assert_eq!(step, Transition::Completed);
            assert_eq!(game.public.round, 2);
        }
    }

    #[test]
    fn d018_rejects_an_illegal_site_without_charging() {
        let mut game = offered(2);
        let before = game.state_hash();
        // Cell 0 is a room, and an answer without a cell is no Farmland use.
        let no_detail = PendingResolution::Custom {
            payload: json!({ "action": "accept" }),
        };
        for answer in [accept(0), accept(99), no_detail] {
            assert!(game.resolve_pending_and_resume(answer).is_err());
            assert_eq!(game.state_hash(), before);
            assert!(game.pending().is_some_and(is_paid_farmland_offer));
        }
    }

    #[test]
    fn d018_is_paid_before_the_harvest_feeds_the_family() {
        let mut game = before_first_harvest();
        game.apply_with_decisions(last_worker()).expect("last work");
        assert!(game.pending().is_some_and(is_paid_farmland_offer));
        assert_eq!(game.public.round, 4);
        assert_eq!(game.public.players[0].begging, 0);
        assert_replays(&game);

        let mut declined = game.clone();
        declined
            .resolve_pending_and_resume(decline())
            .expect("decline");
        game.resolve_pending_and_resume(accept(4)).expect("accept");
        for finished in [&declined, &game] {
            assert_eq!(finished.public.round, 5);
            assert_replays(finished);
        }
        assert_eq!(game.public.players[0].farm_fields(), 1);
        assert_eq!(
            game.public.players[0].begging,
            declined.public.players[0].begging + 1,
            "the food spent on D018 is missing at the feeding"
        );
    }

    #[test]
    fn d018_headless_harvest_declines_and_replays() {
        let mut game = before_first_harvest();
        let wood = game.public.players[0].supply.get(Good::Wood);
        game.apply(last_worker()).expect("headless harvest");
        assert!(game.pending().is_none());
        assert_eq!(game.public.round, 5);
        assert_eq!(game.public.players[0].supply.get(Good::Wood), wood);
        assert_eq!(game.public.players[0].farm_fields(), 0);
        assert_replays(&game);
    }

    /// Move a dealt card of seat 0 straight to the played area.
    fn put_in_play(game: &mut Game, id: &str) {
        let hand = &mut game.cards.hands[0];
        let index = hand.iter().position(|card| card == id).expect("dealt");
        let card = hand.remove(index);
        game.public.players[0].played_cards.push(card);
    }

    #[test]
    fn d018_and_night_school_student_are_both_answered_before_the_harvest() {
        let mut game = offered(4);
        game.resolve_pending_and_resume(decline()).expect("decline");
        put_in_play(&mut game, "A152");
        let grove = Action {
            space: Space::Grove,
            detail: Detail::None,
        };
        for round in 2..=4 {
            assert_eq!(game.public.round, round);
            for space in [
                Space::DayLaborer,
                Space::ClayPit,
                Space::ReedBank,
                Space::GrainSeeds,
                Space::Fishing,
                Space::Forest,
                Space::Copse,
            ] {
                work(&mut game, space, Detail::None);
            }
            if round < 4 {
                game.apply(grove.clone()).expect("headless round");
            }
        }

        let mut headless = game.clone();
        headless.apply(grove.clone()).expect("headless harvest");
        assert_eq!(headless.public.round, 5);
        assert_eq!(headless.public.players[0].supply.get(Good::Wood), 2);

        game.apply_with_decisions(grove).expect("last work");
        assert!(game.pending().is_some_and(is_paid_farmland_offer));
        let step = game.resolve_pending_and_resume(accept(4)).expect("accept");
        assert!(matches!(step, Transition::Paused(_)));
        assert!(game.pending().is_some_and(is_night_school_offer));
        game.resolve_pending_and_resume(decline()).expect("decline");
        assert_eq!(game.public.round, 5);
        assert_eq!(game.public.players[0].farm_fields(), 1);
    }

    #[test]
    fn d018_farmland_use_keeps_the_owners_two_field_plow() {
        let mut game = before_last_worker(2);
        put_in_play(&mut game, "E017");
        game.apply_with_decisions(last_worker()).expect("last work");
        assert!(farmland_plow_options(&game, 0).contains(&vec![4, 3]));
        let detail = Detail::PlowTwo { cells: [4, 3] };
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: json!({ "action": "accept", "detail": detail }),
        })
        .expect("two fields for one payment");
        assert_eq!(game.public.players[0].farm_fields(), 2);
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 0);
        assert_eq!(game.public.round, 2);
    }
}
