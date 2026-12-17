use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::{Config, Game};

#[test]
fn one_pool_respects_player_counts_and_leaves_cardless_deals_unchanged() {
    for players in 2..=4 {
        let set = card_set_for_game(players, true);
        set.validate(players).unwrap();
        for id in ["A040", "B030", "B038", "B100"] {
            assert!(set.definition(id).is_some(), "{id} at {players}");
        }
        for (id, min) in [("A145", 3), ("A157", 4), ("D157", 4)] {
            assert_eq!(set.definition(id).is_some(), players >= min, "{id}");
        }
        let config = Config {
            players,
            seed: 115,
            ..Config::default()
        };
        let game = Game::with_cards(config.clone(), set).unwrap();
        let save = game.save_json().unwrap();
        assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
        let empty = Game::with_cards(config.clone(), card_set_for_game(players, false)).unwrap();
        assert_eq!(empty.state_hash(), Game::new(config).state_hash());
    }
}
