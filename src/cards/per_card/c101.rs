// C101 屋台の所有者 (Stall Holder) — see data/bga-card-base-ledger.csv, row C101.
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Spec: data/bga-card-specs/C101.json. Printed: no cost, no prerequisites,
// 0 printed points. Once per round, at any time, the owner may trade 2 grain
// for 1 bonus point plus food scaled to the number of unfenced stables on the
// farm (0/1/2/3/4 -> 1/2/3/4/5 food).
use crate::cards::*;
use crate::model::Player;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C101".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![
                    AnytimeWindowKind::OwnTurnBeforeWork,
                    AnytimeWindowKind::OwnTurnAfterWork,
                ],
                frequency: AnytimeFrequency::OncePerRound,
                commit_boundary: CommitBoundary::ReversibleUntilBarrier,
                triggers_downstream: false,
                action: AnytimeActionKind::FarmExchange(AnytimeExchange::StallHolder),
            }),
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

pub(crate) fn apply(p: &mut Player) -> Result<(), String> {
    let stables = crate::field_crop_batch3_ops::count_unfenced_stables(&p.farm);
    let trade = crate::anytime_free_action_ops::apply_stall_holder_trade(
        &mut p.supply,
        stables as u32,
        false,
    )
    .map_err(|e| format!("stall holder: {e:?}"))?;
    let added = trade.bonus_points as i32;
    p.bonus_points = p
        .bonus_points
        .checked_add(added)
        .ok_or("point overflow")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::verified_basic_card_set;
    use crate::engine::{AnytimePayload, FreeAction};
    use crate::model::{Cell, Config, Game, Good, Tile};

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

    // Unit-level: the trade applies at any stable count, and food scales 1:1
    // with the number of unfenced stables (0 -> 1 food, 4 -> 5 food).
    #[test]
    fn trade_gains_food_scaled_to_unfenced_stables() {
        assert_trade(0, 1);
        assert_trade(1, 2);
        assert_trade(2, 3);
        assert_trade(3, 4);
        assert_trade(4, 5);
    }

    // The source enumerates 0..=4 stables only; the food formula caps the
    // count at 4 (so 5+ stables still yield 5 food).
    #[test]
    fn trade_caps_food_at_five() {
        let mut p = player_with_stables(6, 10);
        apply(&mut p).expect("trade succeeds");
        assert_eq!(p.supply.get(Good::Grain), 8);
        assert_eq!(p.supply.get(Good::Food), 5);
        assert_eq!(p.bonus_points, 1);
    }

    #[test]
    fn insufficient_grain_refuses_the_trade() {
        let mut p = player_with_stables(2, 1);
        assert!(apply(&mut p).is_err());
        assert_eq!(p.supply.get(Good::Grain), 1, "grain not paid");
        assert_eq!(p.supply.get(Good::Food), 0, "no food gained");
        assert_eq!(p.bonus_points, 0, "no bonus point");
    }

    // Spec-level: C101 declares the once-per-round StallHolder anytime effect.
    fn is_stall_holder(definition: &CardDefinition) -> bool {
        definition.effects.iter().any(|effect| {
            matches!(
                effect,
                CardEffect::Anytime(AnytimeSpec {
                    frequency: AnytimeFrequency::OncePerRound,
                    action: AnytimeActionKind::FarmExchange(AnytimeExchange::StallHolder),
                    ..
                })
            )
        })
    }

    #[test]
    fn stall_holder_definition_declares_once_per_round_stall_holder() {
        let definition = card_definition();
        assert!(is_stall_holder(&definition));
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        // The band-C chain picks up per-card definitions by id prefix, so the
        // definition must be reachable through the printed band pool when
        // registered in a test set (verified by the engine test below).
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
            hand.retain(|id| id != "C101");
        }
        game.cards.undealt.retain(|id| id != "C101");
        game.public.players[0].played_cards.push("C101".to_owned());
        game.public.active_player = 0;
        game.public.players[0].supply.set(Good::Grain, 2);
        // Game::with_cards seeds starting food (2 for the start player, 3 for
        // the others); zero it so the post-trade food assertion is deterministic.
        game.public.players[0].supply.set(Good::Food, 0);
        for cell in game.public.players[0].farm.iter_mut().take(2) {
            cell.tile = Tile::Empty;
            cell.stable = true;
        }
        game
    }

    fn stall_holder_action() -> FreeAction {
        FreeAction::CardAnytime {
            card_id: "C101".to_owned(),
            effect_index: 0,
            payload: AnytimePayload::Simple,
        }
    }

    // Engine-level: the own-turn free action is offered and applies the trade.
    #[test]
    fn stall_holder_is_offered_and_applies_once_per_round() {
        let mut game = game_with_c101();
        let action = stall_holder_action();
        assert!(
            game.legal_anytime_actions(0).contains(&action),
            "C101 should be offered while the farm has unfenced stables"
        );
        game.apply_free(0, action.clone())
            .expect("C101 free action applies");
        let p = &game.public.players[0];
        assert_eq!(p.supply.get(Good::Grain), 0, "2 grain paid");
        assert_eq!(p.supply.get(Good::Food), 3, "2 unfenced stables -> 3 food");
        assert_eq!(p.bonus_points, 1, "1 bonus point");

        // Once per round: the second use is not offered and fails outright.
        assert!(!game.legal_anytime_actions(0).contains(&action));
        assert!(game.apply_free(0, action).is_err());
    }

    // The own-turn window gate: C101 is not offered outside the owner's turn.
    #[test]
    fn stall_holder_is_unavailable_when_not_own_turn() {
        let mut game = game_with_c101();
        game.public.active_player = 1; // active player is seat 1, not seat 0
        assert!(!game.legal_anytime_actions(0).contains(&stall_holder_action()));
    }
}
