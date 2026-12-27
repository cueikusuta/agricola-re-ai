// D058 (Gritter) - per-card definition (Issue #3725).
// Plain comments only: this file is included via a generated mod block.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination,
};
use crate::model::Good;

/// Returns the CardDefinition for D058 (Gritter).
///
/// Minor improvement, cost 1 wood, 0 printed points, playable from round 5
/// (ledger row D058: cost wood:1, prerequisite round-5-or-later). Printed
/// text (ledger card_text): at the end of an action in which vegetables
/// were sown in a field, gain 1 food per vegetable field (including new
/// ones).
///
/// Interpretation (cross-checked 2026-12-27): the English text reads "At
/// the end of each action in which you sow vegetables in a field, you get
/// 1 food for each vegetable field you have (including the new ones)"
/// (third-party BGA wiki card list https://agricola.cloudfree.jp/cardlist_en/
/// and the Unofficial Agriola Compendium
/// https://www.reedstonefood.com/agricola/compendium; both non-official).
/// "Vegetable field" = a field with at least 1 vegetable marker standing
/// on it after the sow resolves, so the count includes fields planted by
/// the triggering action and naturally excludes supply vegetables. The
/// trigger is any action that sows vegetables (not only unconditional
/// Sow actions), matching the printed wording; the after-sow dispatcher
/// payload records which fields were planted with vegetables in this
/// action, and the handler counts standing vegetable fields on the farm
/// (farm tiles plus virtual card fields) at that moment.
///
/// The pre-existing open PR #1620 (batch #585) prototyped this card with
/// the same shape in band_d.rs on a separate branch; this Issue implements
/// it on main's current after-sow foundation as a per-card file instead.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D058".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumRound(5),
            },
            CardEffect::AfterSowGainPerVegetableField {
                good: Good::Food,
                amount: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{all_per_card_definitions, can_play, card_set_for_game, CardEffect, CardKind, CardRequirement};
    use crate::engine::{Action, Detail, Plant};
    use crate::model::{Config, Crop, Game, Good, Player, Space, Tile};

    const CARD: &str = "D058";

    fn game_with_d058() -> Game {
        let set = card_set_for_game(2, true);
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 3725,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("D058 scenario game");
        let owner = game.public.active_player;
        game.public.players[owner]
            .played_cards
            .push(CARD.to_owned());
        game
    }

    fn sow(owner: usize, cell: usize, crop: Crop) -> Action {
        let _ = owner;
        Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![Plant {
                    cell,
                    crop,
                    extra: false,
                }],
                bake: 0,
            },
        }
    }

    #[test]
    fn d058_definition_matches_ledger_and_registers_once() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 1)]);
        assert_eq!(definition.points, 0);
        assert_eq!(definition.post_play, crate::cards::PostPlayDestination::PlayedArea);
        assert_eq!(definition.effects.len(), 2);
        let CardEffect::Prerequisite { rule } = &definition.effects[0] else {
            panic!("D058 starts with its prerequisite");
        };
        assert_eq!(*rule, CardRequirement::MinimumRound(5));
        assert!(matches!(
            definition.effects[1],
            CardEffect::AfterSowGainPerVegetableField {
                good: Good::Food,
                amount: 1
            }
        ));
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|c| c.id == CARD)
                .count(),
            1
        );
        for players in 2..=4 {
            assert_eq!(
                card_set_for_game(players, true).definition(CARD),
                Some(&definition)
            );
        }
        // Prerequisite gate: round 4 or earlier refuses, round 5 allows.
        let mut player = Player::new(0, 0);
        player.supply.wood = 1;
        assert!(!can_play(&crate::cards::card_set_for_game(2, true), &definition, &player, 4, 0));
        assert!(can_play(&crate::cards::card_set_for_game(2, true), &definition, &player, 5, 0));
    }

    #[test]
    fn d058_pays_per_vegetable_field_including_newly_sown_via_game_apply() {
        let mut game = game_with_d058();
        let owner = game.public.active_player;
        let player = &mut game.public.players[owner];
        // One standing vegetable field plus vegetables only in supply
        // (supply vegetables must never count).
        player.farm[0].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        player.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        player.supply.vegetable = 1;
        player.supply.food = 0;
        // Sow a vegetable on the empty field through the ordinary work path.
        game.execute_work(owner, &sow(owner, 1, Crop::Vegetable))
            .expect("sowing a vegetable must succeed");
        // Two vegetable fields now stand (existing + newly sown) -> +2 food.
        assert_eq!(
            game.public.players[owner].supply.food, 2,
            "1 food per vegetable field including the newly sown one"
        );
        assert!(matches!(
            game.public.players[owner].farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                ..
            }
        ));
    }

    #[test]
    fn d058_does_not_pay_when_no_vegetable_was_sown() {
        let mut game = game_with_d058();
        let owner = game.public.active_player;
        let player = &mut game.public.players[owner];
        player.farm[0].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        player.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        player.supply.grain = 1;
        player.supply.food = 5;
        // A grain-only sow never triggers D058, even with a vegetable
        // field already standing.
        game.execute_work(owner, &sow(owner, 1, Crop::Grain))
            .expect("sowing grain must succeed");
        assert_eq!(
            game.public.players[owner].supply.food, 5,
            "no vegetable sown in this action -> no food"
        );
    }

    #[test]
    fn d058_pays_once_per_action_not_per_new_field() {
        let mut game = game_with_d058();
        let owner = game.public.active_player;
        let player = &mut game.public.players[owner];
        player.farm[0].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        player.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        player.supply.vegetable = 2;
        player.supply.food = 0;
        let action = Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![
                    Plant {
                        cell: 0,
                        crop: Crop::Vegetable,
                        extra: false,
                    },
                    Plant {
                        cell: 1,
                        crop: Crop::Vegetable,
                        extra: false,
                    },
                ],
                bake: 0,
            },
        };
        game.execute_work(owner, &action)
            .expect("sowing two vegetable fields must succeed");
        assert_eq!(
            game.public.players[owner].supply.food, 2,
            "two standing vegetable fields after the action -> 2 food, once"
        );
    }
}
