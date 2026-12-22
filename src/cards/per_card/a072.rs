// A072 石灰肥料 (Calcium Fertilizers) - per-card definition (Issue #2832).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Space;

/// Returns the CardDefinition for A072 石灰肥料 (Calcium Fertilizers).
///
/// Minor improvement, cost 0, 0 printed points, prerequisite: no field tiles
/// (畑タイルなし). Each time the owner uses a Quarry accumulation space, every
/// planted field of the owner receives one more of its own crop.
///
/// Target-field reading, confirmed against the printed text (ledger
/// `card_text`: 農作物1種類だけ植えてある畑に同じものを1つずつ追加で増やす):
/// the qualifier counts crop KINDS per field, not crop tokens. A field holds
/// exactly one crop kind by engine invariant, so the target is every planted
/// field (remaining >= 1) — the "exactly one crop token" wording belongs to
/// C008 植物性肥料 (OnPlayAddGoodToSingleRemainingFields). The AgricolaDB
/// A072* source note records the same conclusion for the playtest: mixed
/// planting was never distinguished (the engine cannot represent it anyway).
///
/// The trigger spaces follow the A023 採石事業所 precedent for "Quarry
/// accumulation spaces": WesternQuarry (stage 2 round card) and
/// EasternQuarry (stage 4 round card), both stone accumulations. The effect
/// is mandatory and automatic: it resolves inside the after-worker scan
/// (`handle_after_worker_space_add_crop_to_planted_fields`,
/// src/card_events/worker.rs) with no pending decision.
/// Spec: data/bga-card-specs/A072.json.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A072".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::ExactFieldCount(0),
            },
            CardEffect::AfterWorkerSpaceAddCropToPlantedFields {
                spaces: vec![Space::WesternQuarry, Space::EasternQuarry],
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{verified_basic_card_set, CardEffect, CardKind, CardRequirement};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Crop, Game, Space, Tile};

    fn game_with_a072() -> Game {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let config = Config {
            players: 2,
            seed: 72,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != "A072");
        }
        game.cards.undealt.retain(|id| id != "A072");
        game.public.players[0].played_cards.push("A072".to_owned());
        game.public.active_player = 0;
        game
    }

    /// Plants the assertion farm AFTER the round advance: walking rounds runs
    /// the round-4 field phase, which would harvest planted fields. Player 0
    /// keeps one multi-token single-kind grain field (2 = under the stack
    /// cap), one single-token vegetable field and one empty field; player 1
    /// keeps a planted field that must never grow (the card belongs to
    /// player 0).
    fn plant_assertion_fields(game: &mut Game) {
        game.public.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        game.public.players[0].farm[3].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        game.public.players[0].farm[4].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        game.public.players[1].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
    }

    fn place_fill(game: &mut Game) {
        let legal = game.legal_spaces();
        let space = [
            Space::DayLaborer,
            Space::Fishing,
            Space::GrainSeeds,
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
        ]
        .into_iter()
        .find(|space| legal.contains(space))
        .expect("a main action space is always legal");
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("fill placement");
    }

    /// Places fill workers until it is player 0's turn and the Western Quarry
    /// is usable (the stage-2 round card reveals at round 4 at the latest;
    /// its within-stage reveal order is seed-shuffled).
    fn advance_until_own_quarry_turn(game: &mut Game) {
        for _ in 0..60 {
            if game.public.active_player == 0 && game.legal_spaces().contains(&Space::WesternQuarry)
            {
                return;
            }
            place_fill(game);
        }
        panic!("WesternQuarry never became legal for player 0");
    }

    /// Places fill workers until a NEW round has started and it is player 0's
    /// turn again (the Quarry space frees up once per round).
    fn advance_to_next_own_round(game: &mut Game, round_before: u8) {
        for _ in 0..60 {
            if game.public.round != round_before && game.public.active_player == 0 {
                return;
            }
            place_fill(game);
        }
        panic!("the next own round never started");
    }

    fn assert_player0_grown(game: &Game, grain: u8, vegetable: u8) {
        assert_eq!(
            game.public.players[0].farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: grain,
            }
        );
        assert_eq!(
            game.public.players[0].farm[3].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: vegetable,
            }
        );
        assert_eq!(
            game.public.players[0].farm[4].tile,
            Tile::Field {
                crop: None,
                remaining: 0,
            }
        );
    }

    #[test]
    fn a072_declares_quarry_spaces_and_no_field_prerequisite() {
        let definition = card_definition();
        assert_eq!(definition.id, "A072");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        assert!(definition.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::Prerequisite {
                rule: CardRequirement::ExactFieldCount(0)
            }
        )));
        let Some(CardEffect::AfterWorkerSpaceAddCropToPlantedFields { spaces }) =
            definition.effects.iter().find(|effect| {
                matches!(
                    effect,
                    CardEffect::AfterWorkerSpaceAddCropToPlantedFields { .. }
                )
            })
        else {
            panic!("A072 must declare the after-worker crop growth effect");
        };
        assert_eq!(spaces, &vec![Space::WesternQuarry, Space::EasternQuarry]);
        // The card is not part of the printed preset (per_card additions join
        // the verified band-A pool through the generated collector instead).
        let base = verified_basic_card_set(2).expect("two-player base set");
        assert!(base.definitions.iter().all(|card| card.id != "A072"));
    }

    #[test]
    fn a072_grows_every_planted_field_on_quarry_use() {
        let mut game = game_with_a072();
        advance_until_own_quarry_turn(&mut game);
        plant_assertion_fields(&mut game);
        let opponent_farm = game.public.players[1].farm.clone();
        game.apply(Action {
            space: Space::WesternQuarry,
            detail: Detail::None,
        })
        .expect("player 0 uses the Quarry");
        // The multi-token grain field grows too: the printed target counts
        // crop KINDS (1種類), not crop tokens.
        assert_player0_grown(&game, 3, 2);
        assert_eq!(game.public.players[1].farm, opponent_farm);
    }

    #[test]
    fn a072_is_not_triggered_by_non_quarry_spaces() {
        let mut game = game_with_a072();
        plant_assertion_fields(&mut game);
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("player 0 uses the Day Laborer");
        assert_player0_grown(&game, 2, 1);
    }

    #[test]
    fn a072_fires_only_for_the_card_owner() {
        let mut game = game_with_a072();
        advance_until_own_quarry_turn(&mut game);
        plant_assertion_fields(&mut game);
        // Player 0 spends the first placement elsewhere, then player 1 uses
        // the Quarry: the owner's fields must stay untouched.
        place_fill(&mut game);
        assert_eq!(game.public.active_player, 1);
        game.apply(Action {
            space: Space::WesternQuarry,
            detail: Detail::None,
        })
        .expect("player 1 uses the Quarry");
        assert_player0_grown(&game, 2, 1);
    }

    #[test]
    fn a072_grows_again_on_each_later_quarry_use() {
        let mut game = game_with_a072();
        advance_until_own_quarry_turn(&mut game);
        plant_assertion_fields(&mut game);
        game.apply(Action {
            space: Space::WesternQuarry,
            detail: Detail::None,
        })
        .expect("player 0 uses the Quarry (first)");
        assert_player0_grown(&game, 3, 2);
        // Let the round roll over to the next own turn and use the Quarry
        // again: the effect is frequency "every_use". The rollover may run a
        // field phase that harvests a token per field, so re-plant the
        // assertion farm to the known state before the second use.
        let round_before = game.public.round;
        advance_to_next_own_round(&mut game, round_before);
        plant_assertion_fields(&mut game);
        game.apply(Action {
            space: Space::WesternQuarry,
            detail: Detail::None,
        })
        .expect("player 0 uses the Quarry (second)");
        assert_player0_grown(&game, 3, 2);
    }

    #[test]
    fn a072_leaves_fields_at_the_stack_cap_unchanged() {
        let mut game = game_with_a072();
        advance_until_own_quarry_turn(&mut game);
        plant_assertion_fields(&mut game);
        // Both fields are at the engine's stack cap (grain 3, vegetable 2):
        // the printed +1 has no larger stack to enter, so the use resolves
        // without failing the placement and both fields stay put.
        game.public.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        game.public.players[0].farm[3].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        game.apply(Action {
            space: Space::WesternQuarry,
            detail: Detail::None,
        })
        .expect("a Quarry use with capped fields still resolves");
        assert_player0_grown(&game, 3, 2);
    }
}
