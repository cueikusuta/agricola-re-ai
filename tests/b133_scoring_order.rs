//! B133's vegetables must be visible to all scoring rules, including D100.
use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::model::{Good, Improvement, Player};
use agricola_re_ai::score::{score_with_cards, standings_with_cards};

#[test]
fn village_peasant_vegetables_count_before_sovereign_checks_max_categories() {
    for seats in [3, 4] {
        let cards = card_set_for_game(seats, true);
        assert!(cards.definition("B133").is_some());
        assert!(cards.definition("D100").is_some());
        let mut player = Player::new(0, 0);
        player.improvements.push(Improvement::Fireplace2);
        player.played_cards = vec!["B133".into(), "D100".into(), "B080".into()];
        player.supply.set(Good::Vegetable, 3);

        let score = score_with_cards(agricola_re_ai::score::ScoringInput::new(&player, 0), &cards);
        assert_eq!(score.categories["vegetables"], 4);
        assert_eq!(score.categories["card_bonus"], 1);
        let mut players = vec![player.clone()];
        players.extend((1..seats).map(|seat| Player::new(seat, 0)));
        assert_eq!(standings_with_cards(&agricola_re_ai::score::ScoringInput::with_uniform_hand_len(&players, 0), &cards).unwrap().scores[0], score);
        assert_eq!(score_with_cards(agricola_re_ai::score::ScoringInput::new(&player, 0), &cards), score);
        assert_eq!(player.supply.get(Good::Vegetable), 3);

        player.played_cards.retain(|id| id != "B133");
        let no_bundle = score_with_cards(agricola_re_ai::score::ScoringInput::new(&player, 0), &cards);
        assert_eq!(no_bundle.categories["vegetables"], 3);
        assert_eq!(no_bundle.categories["card_bonus"], 0);

        player.played_cards.insert(0, "B133".into());
        for (stock, vegetable_points, sovereign_points) in [(0, 1, 0), (2, 3, 0), (4, 4, 1)] {
            player.supply.set(Good::Vegetable, stock);
            let score = score_with_cards(agricola_re_ai::score::ScoringInput::new(&player, 0), &cards);
            assert_eq!(score.categories["vegetables"], vegetable_points);
            assert_eq!(score.categories["card_bonus"], sovereign_points);
            assert_eq!(player.supply.get(Good::Vegetable), stock);
        }
    }
}
