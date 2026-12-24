use crate::cards::{CardDefinition, CardKind, PostPlayDestination};

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B120".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        // engine::placement_income handles both legality and payment before the action.
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::{placement_payer, Action, Detail};
    use crate::model::{Config, Game, Good, Improvement, RoundCard, Space};

    fn place(space: Space, detail: Detail) -> Action {
        Action { space, detail }
    }

    fn setup() -> Game {
        let seed = (0..128)
            .find(|&seed| {
                let game = Game::new(Config {
                    players: 4,
                    seed,
                    ..Config::default()
                });
                game.public.revealed[0] == RoundCard::MajorImprovement
            })
            .unwrap();
        let cards = card_set_for_game(4, true);
        let mut hands = vec![vec!["B120".into()], vec![], vec![], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut deck = cards
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != "B120");
            for (seat, hand) in hands.iter_mut().enumerate() {
                let cap = if seat == 0 && kind == CardKind::Occupation {
                    6
                } else {
                    7
                };
                hand.extend(deck.by_ref().take(cap).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 4,
                seed,
                ..Config::default()
            },
            cards,
            hands,
            0,
        )
        .unwrap();
        game.apply(place(
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "B120".into(),
            },
        ))
        .unwrap();
        for space in [Space::GrainSeeds, Space::ClayPit, Space::ReedBank] {
            game.apply(place(space, Detail::None)).unwrap();
        }
        let cell = game.detail_hints(Space::Farmland).plow_cells[0];
        game.apply(place(Space::Farmland, Detail::Plow { cell }))
            .unwrap();
        for space in [Space::Fishing, Space::Copse, Space::Grove] {
            game.apply(place(space, Detail::None)).unwrap();
        }
        assert_eq!((game.public.round, game.public.active_player), (2, 0));
        game
    }

    #[test]
    fn sweep_pays_for_a_fireplace_after_reload() {
        let mut game = Game::load_json(&setup().save_json().unwrap()).unwrap();
        assert_eq!(game.public.players[0].supply.get(Good::Clay), 0);
        game.apply(place(
            Space::MajorImprovement,
            Detail::Buy {
                improvement: Improvement::Fireplace2,
                instant_bake: 0,
            },
        ))
        .unwrap();
        assert_eq!(game.public.players[0].supply.get(Good::Clay), 0);
    }

    #[test]
    fn sweep_only_pays_the_owner_on_the_bga_neighbor() {
        let mut game = setup();
        let defs = [card_definition()];
        for count in [1, 2, 7, 8, 9, 13, 14] {
            game.public.revealed = RoundCard::ALL.iter().copied().take(count).collect();
            for (index, card) in game.public.revealed.iter().enumerate() {
                let space = Some(Space::from(*card));
                for seat in [0, 1] {
                    let player = &game.public.players[seat];
                    let payer = placement_payer(&defs, player, &game.public, space);
                    let eligible = seat == 0 && count != 14 && index + 2 == count;
                    assert_eq!(
                        payer.supply.get(Good::Clay),
                        player.supply.get(Good::Clay) + if eligible { 2 } else { 0 }
                    );
                }
            }
        }
    }
}
