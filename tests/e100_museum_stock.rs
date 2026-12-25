use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Space};

#[test]
fn museum_caretaker_awards_only_on_work_phase_start_with_all_six_goods_in_stock() {
    for players in 2..=4 {
        let deck = card_set_for_game(players, true);
        // The experimental deal pool grows with every implemented card, so the
        // seeded search for a deal that puts E100 in the starting player's hand
        // needs a wide enough window: any added card reshuffles every seed and
        // the per-seed hit rate is only a few percent (7 occupations out of the
        // whole pool). 2048 seeds keep the miss probability negligible while the
        // loop still stops at the first hit.
        let mut game = (1..=2048)
        // C140 包装の達人 (3+/4p occupation) joining the deal pool reshuffled
        // the 3p/4p decks, exhausting the old 256-seed window (the a054
        // precedent): widen the search, keep the normally-dealt contract.
            .find_map(|seed| {
                let game = Game::with_cards(
                    Config {
                        players,
                        seed,
                        additional_action_space_enabled: false,
                    },
                    deck.clone(),
                )
                .unwrap();
                let start = game.public.active_player;
                game.cards.hands[start]
                    .iter()
                    .any(|id| id == "E100")
                    .then_some(game)
            })
            .expect("Museum Caretaker normally dealt");
        let owner = game.public.active_player;
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "E100".into(),
            },
        })
        .unwrap();

        let target = [
            (Good::Wood, Space::Forest),
            (Good::Clay, Space::ClayPit),
            (Good::Reed, Space::ReedBank),
            (Good::Grain, Space::GrainSeeds),
            (Good::Stone, Space::WesternQuarry),
            (Good::Vegetable, Space::VegetableSeeds),
        ];
        let fallback = [
            Space::Fishing,
            Space::DayLaborer,
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
            Space::Grove,
            Space::Copse,
            Space::TravelingPlayers,
            Space::Hollow,
        ];
        let mut incomplete_start = false;
        let mut complete_starts = 0;
        while game.public.round < 14 && complete_starts < 2 {
            let round = game.public.round;
            let old_points = game.public.players[owner].bonus_points;
            let legal = game.legal_spaces();
            let wanted = if game.public.active_player == owner {
                let supply = &game.public.players[owner].supply;
                target
                    .iter()
                    .find(|&&(good, space)| supply.get(good) == 0 && legal.contains(&space))
                    .map(|&(_, space)| space)
            } else {
                None
            };
            let space = wanted
                .or_else(|| fallback.into_iter().find(|space| legal.contains(space)))
                .expect("ordinary work action available");
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();

            let p = &game.public.players[owner];
            let new_round = game.public.round != round;
            let all_six = target.iter().all(|&(good, _)| p.supply.get(good) > 0);
            if new_round {
                complete_starts += usize::from(all_six);
                incomplete_start |= !all_six;
            }
            assert_eq!(p.bonus_points - old_points, i32::from(new_round && all_six));
            assert_eq!(p.card_points, 0);
            assert!(game
                .public
                .players
                .iter()
                .filter(|p| p.id != owner)
                .all(|p| p.bonus_points == 0));
        }
        assert!(incomplete_start);
        assert_eq!(complete_starts, 2, "{players} players");
        let save = game.save_json().unwrap();
        assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
    }
}
