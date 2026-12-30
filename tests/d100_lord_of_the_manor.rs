//! D100's score is exercised through a genuine fixed-deal simulation and replay.

use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space};
use agricola_re_ai::score::standings_for_game;

const CAPPED: [&str; 8] = [
    "fields",
    "pastures",
    "grain",
    "vegetables",
    "sheep",
    "boar",
    "cattle",
    "fenced_stables",
];

fn assert_score(game: &Game) {
    let standings = standings_for_game(game).unwrap();
    for (seat, result) in standings.scores.iter().enumerate() {
        let played = game.public.players[seat]
            .played_cards
            .iter()
            .any(|id| id == "D100");
        let expected = if played {
            CAPPED
                .iter()
                .filter(|&&category| result.categories[category] == 4)
                .count() as i32
        } else {
            0
        };
        assert_eq!(
            result.categories["card_bonus"], expected,
            "seat {seat}: only D100's owner gets the number of max-four categories"
        );
        assert_eq!(result.total, result.categories.values().sum::<i32>());
    }
}

#[test]
fn d100_real_four_player_scoring_at_field_threshold_and_end_game_replays() {
    let set = card_set_for_game(4, true);
    assert!(set.definition("D100").is_some());
    let mut hands = vec![vec!["D100".to_owned()], vec![], vec![], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "D100");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = usize::from(seat == 0 && kind == CardKind::Occupation);
            hand.extend(pool.by_ref().take(7 - reserved).map(|card| card.id.clone()));
        }
    }
    let config = Config {
        players: 4,
        seed: 100,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config, set, hands, 0).unwrap();
    let mut seen_three = false;
    let mut seen_four = false;
    for _ in 0..120 {
        if game.public.finished {
            break;
        }
        let actor = game.public.active_player;
        let owner = &game.public.players[0];
        let legal = game.legal_spaces();
        let (space, detail) = if actor == 0
            && !owner.played_cards.iter().any(|id| id == "D100")
            && legal.contains(&Space::Lessons)
        {
            (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "D100".to_owned(),
                },
            )
        } else if actor == 0
            && owner.farm_fields() < 5
            && legal.contains(&Space::Farmland)
        {
            (
                Space::Farmland,
                Detail::Plow {
                    cell: game.detail_hints(Space::Farmland).plow_cells[0],
                },
            )
        } else {
            let preference = if actor == 0 && owner.supply.food < 5 {
                [Space::DayLaborer, Space::Fishing, Space::GrainSeeds]
            } else {
                [Space::GrainSeeds, Space::DayLaborer, Space::Fishing]
            };
            let space = preference
                .into_iter()
                .chain([
                    Space::Forest,
                    Space::ClayPit,
                    Space::ReedBank,
                    Space::Grove,
                    Space::Copse,
                    Space::Hollow,
                    Space::TravelingPlayers,
                    Space::ResourceMarket,
                ])
                .find(|space| legal.contains(space))
                .expect("ordinary worker placement");
            (space, Detail::None)
        };
        game.apply(Action { space, detail }).unwrap_or_else(|error| {
            panic!(
                "R{} seat {actor} {space:?}: {error}",
                game.public.round
            )
        });
        assert_score(&game);
        let fields = standings_for_game(&game).unwrap().scores[0].categories["fields"];
        seen_three |= fields == 3;
        seen_four |= fields == 4;
    }
    assert!(game.public.finished);
    assert!(seen_three && seen_four, "real four-to-five field boundary");
    assert!(game.public.players[0].played_cards.iter().any(|id| id == "D100"));
    let standings = standings_for_game(&game).unwrap();
    assert_eq!(standings.scores[0].categories["fields"], 4);
    assert!(standings.scores[0].categories["card_bonus"] >= 1);
    game.validate().unwrap();
    let replay = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_eq!(replay.state_hash(), game.state_hash());
    assert_eq!(standings_for_game(&replay).unwrap(), standings);
}
