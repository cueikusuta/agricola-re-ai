// B031 製陶所の敷地 (Pottery Yard) - per-card definition (Issue #3111, wave 2).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Migrated from band_b.rs (the literal used to live in the B-band output).
// Keeping both a band literal and this file would be a duplicate definition
// site that scripts/audit_card_reachability.py --check rejects, so the band
// literal and its b031_* tests were removed from band_b.rs / band_b_tests.rs.
// The shared vocabulary (`ScoreBonusRule::UnusedFarmAdjacentPair`,
// `Improvement::LargePottery`, `farm_geometry::has_adjacent_unused_pair`)
// is untouched.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination, ScoreBonusRule,
};
use crate::model::Improvement;

/// Returns the CardDefinition for B031 製陶所の敷地 (Pottery Yard).
///
/// Minor improvement, no cost, 1 printed point. Prerequisite:
/// 「製陶所(またはその改良進歩)」, expressed as an OR over the Improvement
/// vocabulary (`CardRequirement::HasImprovementAnyOf`): the owner must hold
/// the major Pottery or its upgrade 大製陶所 (D060, `Improvement::LargePottery`).
/// Printed text (ledger `card_text`, our own transcription): at scoring, if
/// there are 2 or more adjacent unused farm spaces, gain 2 bonus points; the
/// ordinary unused-space penalty is unchanged.
///
/// "Unused" is the `farmyard_all_used` complement (`Tile::Empty` without a
/// stable) and adjacency is orthogonal, both read through
/// `farm_geometry::has_adjacent_unused_pair` inside the
/// `ScoreBonusRule::UnusedFarmAdjacentPair` arm of `src/cards/scoring.rs`.
///
/// Sources: ledger `card_text` (operating authority), printed card
/// (agricola.cloudfree.jp ?p=3226) and data/bga-card-specs/B031.json, which
/// agree. Reached through the build.rs per-card collector, so the default
/// registry registers B031 exactly once.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B031".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 1,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::HasImprovementAnyOf {
                    improvements: vec![Improvement::Pottery, Improvement::LargePottery],
                },
            },
            CardEffect::EndGameBonus {
                rule: ScoreBonusRule::UnusedFarmAdjacentPair,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        can_play, end_game_bonus, CardEffect, CardKind, CardRequirement, CardSet,
        PostPlayDestination, ScoreBonusRule,
    };
    use crate::model::{Improvement, Player, Tile};
    use crate::registry::build_default_registry;

    fn set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    #[test]
    fn b031_definition_matches_the_printed_card() {
        let set = set();
        let card = set.definition("B031").expect("B031 must be registered");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty(), "B031 is printed without a cost");
        assert_eq!(card.points, 1, "B031 prints 1 victory point");
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert!(
            card.effects.iter().any(|e| matches!(
                e,
                CardEffect::Prerequisite {
                    rule: CardRequirement::HasImprovementAnyOf { improvements }
                } if improvements == &vec![Improvement::Pottery, Improvement::LargePottery]
            )),
            "the printed prerequisite 製陶所(またはその改良進歩) is an OR over the major Pottery and its upgrade 大製陶所 (Large Pottery)"
        );
        assert!(
            card.effects.iter().any(|e| matches!(
                e,
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::UnusedFarmAdjacentPair
                }
            )),
            "the printed scoring effect is the adjacent-unused-pair bonus"
        );
    }

    #[test]
    fn b031_prerequisite_requires_the_major_pottery() {
        let set = set();
        let card = set.definition("B031").expect("B031 must be registered");
        let mut p = Player::new(0, 0);
        assert!(
            !can_play(&set, card, &p, 1, 0),
            "without any major improvement the prerequisite fails"
        );
        p.improvements.push(Improvement::Well);
        assert!(
            !can_play(&set, card, &p, 1, 0),
            "a different major improvement does not satisfy 製陶所"
        );
        p.improvements.push(Improvement::Pottery);
        assert!(
            can_play(&set, card, &p, 1, 0),
            "owning the Pottery satisfies the printed prerequisite"
        );
    }

    #[test]
    fn b031_prerequisite_accepts_the_large_pottery_upgrade() {
        let set = set();
        let card = set.definition("B031").expect("B031 must be registered");
        // 大製陶所 (D060 Large Pottery) satisfies the printed OR prerequisite
        // 「製陶所(またはその改良進歩)」 just like the base Pottery does.
        let mut p = Player::new(0, 0);
        assert!(
            !can_play(&set, card, &p, 1, 0),
            "without any relevant improvement the prerequisite fails"
        );
        p.played_cards.push("D060".into());
        assert!(
            can_play(&set, card, &p, 1, 0),
            "a played D060 Large Pottery satisfies the printed OR prerequisite"
        );
        p.played_cards.clear();
        p.improvements.push(Improvement::LargePottery);
        assert!(
            can_play(&set, card, &p, 1, 0),
            "owning Large Pottery satisfies the printed OR prerequisite"
        );
        // Either branch of the OR is sufficient; owning both still plays.
        p.improvements.push(Improvement::Pottery);
        assert!(
            can_play(&set, card, &p, 1, 0),
            "owning either improvement satisfies the OR prerequisite"
        );
    }

    #[test]
    fn b031_scoring_two_when_two_unused_spaces_are_adjacent() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B031".into());
        // Default farm: rooms at cells 0 and 5, the other 13 cells Empty
        // without stables — cells 1 and 6 share an edge, so a pair exists.
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            2,
            "two adjacent unused farmyard spaces grant the printed +2"
        );
        // Without the card in play the bonus cannot fire.
        let q = Player::new(0, 0);
        assert_eq!(end_game_bonus(&set, crate::score::ScoringInput::new(&q, 0)), 0);
    }

    #[test]
    fn b031_scoring_zero_when_no_two_unused_spaces_touch() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B031".into());
        // Checkerboard: every even-index cell becomes a field. Orthogonal
        // steps are ±1 and ±5 (both odd), so neighbours always differ in
        // index parity — the remaining Empty cells (all odd indices) can
        // never share an edge.
        for cell in [2usize, 4, 6, 8, 10, 12, 14] {
            p.farm[cell].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            0,
            "isolated unused spaces grant no bonus"
        );
    }

    #[test]
    fn b031_scoring_a_stable_uses_the_empty_space() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B031".into());
        // Only cells 1 and 6 stay Empty (they share an edge); every other
        // non-room cell becomes a field, so that pair alone carries the +2.
        for cell in [2usize, 3, 4, 7, 8, 9, 10, 11, 12, 13, 14] {
            p.farm[cell].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        assert_eq!(end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)), 2, "the adjacent pair scores");
        // A stable on one half of the pair makes that space used, so no two
        // unused spaces remain adjacent.
        p.farm[6].stable = true;
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            0,
            "a stable on the empty space breaks the pair"
        );
    }

    #[test]
    fn b031_is_registered_and_stays_out_of_the_two_player_preset() {
        let registry = build_default_registry().expect("default registry");
        assert!(
            registry.iter().any(|c| c.external_id == "B031"),
            "B031 must be registered through the per-card collector"
        );
        let preset = crate::cards::verified_basic_card_set(2).expect("two-player preset");
        assert!(
            preset.definition("B031").is_none(),
            "the band pool stays out of the A/B two-player preset (experimental pool only)"
        );
    }
}
