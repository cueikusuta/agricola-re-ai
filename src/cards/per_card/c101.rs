// C101 屋台の所有者 (Stall Holder) — see data/bga-card-base-ledger.csv, row C101.
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Spec: data/bga-card-specs/C101.json. Printed: occupation, no cost, no
// prerequisites, 0 printed points. Once per round, at any time, when the farm
// has 0/1/2/3/4 stables that are not enclosed by fences, the owner may trade
// 2 grain for 1 bonus point and 1/2/3/4/5 food respectively.
use crate::cards::{
    AnytimeActionKind, AnytimeExchange, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind,
    CardDefinition, CardEffect, CardKind, CommitBoundary, PostPlayDestination,
};
use crate::model::Player;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C101".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Anytime(AnytimeSpec {
            allowed_windows: vec![
                AnytimeWindowKind::OwnTurnBeforeWork,
                AnytimeWindowKind::OwnTurnAfterWork,
            ],
            frequency: AnytimeFrequency::OncePerRound,
            commit_boundary: CommitBoundary::ReversibleUntilBarrier,
            triggers_downstream: false,
            action: AnytimeActionKind::FarmExchange(AnytimeExchange::StallHolder),
        })],
        post_play: PostPlayDestination::PlayedArea,
    }
}

pub(crate) fn apply(p: &mut Player) -> Result<(), String> {
    let stables = crate::field_crop_batch3_ops::count_unfenced_stables(&p.farm);
    let unfenced_stables = u32::try_from(stables).map_err(|_| "stable count overflow")?;
    let trade = crate::anytime_free_action_ops::apply_stall_holder_trade(
        &mut p.supply,
        unfenced_stables,
        false,
    )
    .map_err(|e| format!("stall holder: {e:?}"))?;
    let added = i32::try_from(trade.bonus_points).map_err(|_| "point overflow")?;
    p.bonus_points = p.bonus_points.checked_add(added).ok_or("point overflow")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, verified_band_c_cards,
        verified_basic_card_set, CardSet,
    };
    use crate::engine::{ActionWindow, AnytimePayload, FreeAction};
    use crate::model::{pasture_border, Cell, Config, Game, Good, Pasture, Tile};

    const CARD: &str = "C101";

    fn player_with_stables(stable_count: usize, grain: u32) -> Player {
        let mut p = Player::new(0, 0);
        p.supply.set(Good::Grain, grain);
        p.farm = (0..15)
            .map(|i| Cell {
                tile: Tile::Empty,
                stable: i < stable_count,
                ..Cell::default()
            })
            .collect();
        p
    }

    fn assert_trade(stable_count: usize, food_gained: u32) {
        let mut p = player_with_stables(stable_count, 10);
        apply(&mut p).expect("C101 trade succeeds");
        assert_eq!(p.supply.get(Good::Grain), 8, "2 grain paid");
        assert_eq!(p.supply.get(Good::Food), food_gained);
        assert_eq!(p.bonus_points, 1, "1 bonus point");
    }

    #[test]
    fn c101_trade_gains_food_scaled_to_unfenced_stables() {
        assert_trade(0, 1);
        assert_trade(1, 2);
        assert_trade(2, 3);
        assert_trade(3, 4);
        assert_trade(4, 5);
    }

    #[test]
    fn c101_trade_caps_food_at_five() {
        let mut p = player_with_stables(6, 10);
        apply(&mut p).expect("trade succeeds");
        assert_eq!(p.supply.get(Good::Grain), 8);
        assert_eq!(p.supply.get(Good::Food), 5);
        assert_eq!(p.bonus_points, 1);
    }

    #[test]
    fn c101_insufficient_grain_refuses_the_trade() {
        let mut p = player_with_stables(2, 1);
        assert!(apply(&mut p).is_err());
        assert_eq!(p.supply.get(Good::Grain), 1, "grain not paid");
        assert_eq!(p.supply.get(Good::Food), 0, "no food gained");
        assert_eq!(p.bonus_points, 0, "no bonus point");
    }

    #[test]
    fn c101_definition_matches_spec_and_is_registered() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::Anytime(spec)] => {
                assert_eq!(
                    spec.allowed_windows,
                    vec![
                        AnytimeWindowKind::OwnTurnBeforeWork,
                        AnytimeWindowKind::OwnTurnAfterWork,
                    ]
                );
                assert_eq!(spec.frequency, AnytimeFrequency::OncePerRound);
                assert_eq!(
                    spec.commit_boundary,
                    CommitBoundary::ReversibleUntilBarrier
                );
                assert!(!spec.triggers_downstream);
                assert_eq!(
                    spec.action,
                    AnytimeActionKind::FarmExchange(AnytimeExchange::StallHolder)
                );
            }
            other => panic!("unexpected C101 effects: {other:?}"),
        }

        let set = CardSet {
            definitions: vec![definition.clone()],
        };
        let player = Player::new(0, 0);
        assert!(can_play(&set, &definition, &player, 1, 0));

        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        assert_eq!(
            verified_band_c_cards()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        assert!(verified_basic_card_set(2)
            .expect("two-player base set")
            .definition(CARD)
            .is_none());
        for players in 2..=4usize {
            let pool = card_set_for_game(players, true);
            let card = pool
                .definition(CARD)
                .unwrap_or_else(|| panic!("C101 must join the {players}-player pool"));
            assert_eq!(card.kind, CardKind::Occupation);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
        }
        assert!(crate::registry::build_default_registry()
            .expect("default registry builds")
            .get_by_external(CARD)
            .is_some());
    }

    fn game_with_c101() -> Game {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let config = Config {
            players: 2,
            seed: 101,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.players[0].played_cards.push(CARD.to_owned());
        game.public.start_player = 0;
        game.public.active_player = 0;
        game.public.players[0].supply.set(Good::Grain, 2);
        game.public.players[0].supply.set(Good::Food, 0);
        for cell in game.public.players[0].farm.iter_mut().take(2) {
            cell.tile = Tile::Empty;
            cell.stable = true;
        }
        game
    }

    fn stall_holder_action() -> FreeAction {
        FreeAction::CardAnytime {
            card_id: CARD.to_owned(),
            effect_index: 0,
            payload: AnytimePayload::Simple,
        }
    }

    #[test]
    fn c101_is_offered_and_applies_once_per_round() {
        let mut game = game_with_c101();
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnBeforeWork
        );
        let action = stall_holder_action();
        assert!(
            game.legal_anytime_actions(0).contains(&action),
            "C101 should be offered while the farm has unfenced stables and >=2 grain"
        );
        game.apply_free(0, action.clone())
            .expect("C101 free action applies");
        let p = &game.public.players[0];
        assert_eq!(p.supply.get(Good::Grain), 0, "2 grain paid");
        assert_eq!(p.supply.get(Good::Food), 3, "2 unfenced stables -> 3 food");
        assert_eq!(p.bonus_points, 1, "1 bonus point");
        assert_eq!(game.public.card_uses.get(CARD), Some(&1));
        game.validate().expect("valid game state after C101");

        // Once per round: even with 2 more grain, a second use in the same
        // round is not offered and fails outright.
        game.public.players[0].supply.set(Good::Grain, 2);
        assert!(!game.legal_anytime_actions(0).contains(&action));
        assert!(game.apply_free(0, action).is_err());
        let p = &game.public.players[0];
        assert_eq!(
            p.supply.get(Good::Grain),
            2,
            "rejected second use does not pay"
        );
        assert_eq!(p.supply.get(Good::Food), 3);
        assert_eq!(p.bonus_points, 1);
    }

    #[test]
    fn c101_excludes_fenced_stables_from_trade_rate() {
        let mut game = game_with_c101();
        // Put one stable inside a legal 1-cell pasture (cell 3) so the farm
        // has 2 unfenced stables (cells 0, 1) and 1 fenced stable (cell 3).
        let pasture = Pasture {
            id: 1,
            cells: vec![3],
            animal: None,
            quantity: 0,
        };
        game.public.players[0].farm[3].tile = Tile::Pasture { id: 1 };
        game.public.players[0].farm[3].stable = true;
        game.public.players[0].pastures.push(pasture);
        game.public.players[0].fences = pasture_border(&[3]);
        game.validate()
            .expect("valid farm with fenced and unfenced stables");

        let action = stall_holder_action();
        assert!(game.legal_anytime_actions(0).contains(&action));
        game.apply_free(0, action).expect("C101 applies");
        let p = &game.public.players[0];
        assert_eq!(p.supply.get(Good::Grain), 0);
        assert_eq!(
            p.supply.get(Good::Food),
            3,
            "2 unfenced stables -> 3 food (fenced stable not counted)"
        );
        assert_eq!(p.bonus_points, 1);
        game.validate().expect("valid game state after C101");
    }

    #[test]
    fn c101_is_unavailable_when_not_own_turn() {
        let mut game = game_with_c101();
        game.public.active_player = 1;
        assert_eq!(game.current_action_window(0), ActionWindow::Closed);
        assert!(!game.legal_anytime_actions(0).contains(&stall_holder_action()));
        assert!(game.apply_free(0, stall_holder_action()).is_err());
        let p = &game.public.players[0];
        assert_eq!(p.supply.get(Good::Grain), 2);
        assert_eq!(p.supply.get(Good::Food), 0);
        assert_eq!(p.bonus_points, 0);
    }
}
