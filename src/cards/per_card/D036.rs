// D036 品種登録 (Breed Registry) - per-card definition (Issue #2799).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination, ScoreBonusRule,
};
use crate::model::Animal;

/// Returns the CardDefinition for D036 品種登録 (Breed Registry).
///
/// Minor improvement, no cost, 0 printed points. Printed prerequisite
/// 「羊なし」 (ledger `prerequisite` column, spec `no_sheep`): playable only
/// while the owner keeps no sheep. Printed body (ledger `card_text`): at
/// scoring time, if the player has gained at most 2 sheep excluding those
/// obtained in the breeding phase, and has never converted sheep to food
/// during the game, gain 3 bonus points.
///
/// The whole-game bookkeeping lives in the engine, not on this definition:
/// sheep taken from a market space increment
/// `Player::sheep_gained_excluding_breeding` and cooking there sets
/// `Player::sheep_converted_to_food` (src/engine/animals.rs, anytime.rs),
/// while breeding-phase births flow through another path and stay untracked.
/// The scoring rule itself is the shared `ScoreBonusRule::SheepLimitAndNeverCooked`
/// in `src/cards/scoring.rs`.
/// Spec: data/bga-card-specs/D036.json.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D036".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            // 「羊なし」: no sheep in stock at play time (fewer than one).
            CardEffect::Prerequisite {
                rule: CardRequirement::AnimalCountLess {
                    animal: Animal::Sheep,
                    number: 1,
                },
            },
            CardEffect::EndGameBonus {
                rule: ScoreBonusRule::SheepLimitAndNeverCooked,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        end_game_bonus, play, CardEffect, CardKind, CardRequirement, CardSet, ScoreBonusRule,
    };
    use crate::model::{Animal, Pasture, Player};

    fn set_with_d036() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    #[test]
    fn d036_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, "D036");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert!(definition.cost.is_empty(), "no printed cost");
        assert_eq!(definition.points, 0);
        assert_eq!(
            definition.effects,
            vec![
                // 「羊なし」 prerequisite, expressed with the existing
                // strict-upper-bound vocabulary (fewer than 1 sheep).
                CardEffect::Prerequisite {
                    rule: CardRequirement::AnimalCountLess {
                        animal: Animal::Sheep,
                        number: 1,
                    },
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::SheepLimitAndNeverCooked,
                },
            ]
        );
    }

    #[test]
    fn d036_scores_three_only_within_the_sheep_limit() {
        let set = set_with_d036();
        let mut p = Player::new(0, 0);
        p.played_cards = vec!["D036".into()];
        p.sheep_gained_excluding_breeding = 2;
        assert_eq!(end_game_bonus(&set, &p), 3);
        p.sheep_gained_excluding_breeding = 3;
        assert_eq!(end_game_bonus(&set, &p), 0, "three sheep forfeits it");
        p.sheep_gained_excluding_breeding = 1;
        p.sheep_converted_to_food = true;
        assert_eq!(end_game_bonus(&set, &p), 0, "cooking sheep forfeits it");
    }

    #[test]
    fn d036_scores_nothing_while_unplayed() {
        let set = set_with_d036();
        let mut p = Player::new(0, 0);
        p.sheep_gained_excluding_breeding = 0;
        assert_eq!(end_game_bonus(&set, &p), 0);
    }

    #[test]
    fn d036_plays_only_without_sheep() {
        let set = set_with_d036();
        // 「羊なし」: a lone sheep in a pasture blocks the play.
        let mut blocked = Player::new(0, 0);
        blocked.pastures.push(Pasture {
            id: 0,
            cells: vec![2],
            animal: Some(Animal::Sheep),
            quantity: 1,
        });
        let mut hand = vec!["D036".to_owned()];
        assert!(
            play(
                &set,
                &mut hand,
                &mut blocked,
                "D036",
                CardKind::MinorImprovement,
                1,
                0
            )
            .is_err(),
            "one sheep in stock must block the play"
        );
        assert_eq!(hand, vec!["D036".to_owned()], "the card stays in hand");
        assert!(blocked.played_cards.is_empty());

        // With no sheep the play succeeds and the card moves to the played
        // area, where the end-game bonus later applies.
        let mut free = Player::new(0, 0);
        let mut hand = vec!["D036".to_owned()];
        play(
            &set,
            &mut hand,
            &mut free,
            "D036",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .expect("no sheep in stock allows the play");
        assert!(hand.is_empty());
        assert_eq!(free.played_cards, vec!["D036".to_owned()]);
    }
}
