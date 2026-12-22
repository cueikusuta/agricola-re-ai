// B035 装蹄刀 (Hook Knife) - per-card definition.
// Implemented as part of wave 1a (Issue #2876).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for B035 装蹄刀 (Hook Knife).
///
/// Printed contract, in own words: a minor improvement costing 1 wood that
/// prints no points. When it enters play, it starts observing the owner's
/// sheep count. As soon as the owner keeps 9/8/7/6/5/5 or more sheep (by
/// player count 1/2/3/4/5/6), gain 2 bonus points once, immediately.
/// The bonus can be awarded at most once per game. Authority for the wording
/// is the ledger row's original-text field (data/bga-card-base-ledger.csv B035).
///
/// The player-count-dependent threshold uses the shared guard grammar
/// (`CardRequirement::MinimumPlayers` / `CardRequirement::MaximumPlayers`
/// runs). The `CardSet::projected_for_players` keeps only the run for the
/// game's player count at the game entry (src/model.rs setup), so the
/// acquisition scan that fires the effect sees one concrete threshold and
/// never needs a player count of its own.
///
/// The effect is `AfterAnimalAcquisitionBonusPoints`: the bonus points are
/// awarded after every animal acquisition (animal market, accumulation spaces,
/// card-granted placement, breeding births) and awarded at most once per game
/// through `Player::animal_acquisition_bonus_fired`. The points land in
/// `Player::animal_acquisition_bonus_points`.
///
/// Source decision: the threshold is evaluated on an acquisition AFTER the
/// card is in play only. Keeping 9 sheep before playing the knife does not
/// score retroactively, because the printed "as soon as" wording starts the
/// observation at play.
///
/// Reference: titanxxh/open-agricola (Apache-2.0) shared/cards/B/B035_HookKnife.ts
/// confirms the once-per-game guard is a per-card fired flag on the player,
/// and the printed 1-6-player table is card data, not code branches.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B035".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![
            // 1 player: 9 sheep.
            CardEffect::Prerequisite {
                rule: CardRequirement::MaximumPlayers(1),
            },
            CardEffect::AfterAnimalAcquisitionBonusPoints {
                animal: crate::model::Animal::Sheep,
                threshold: 9,
                points: 2,
                food: 0,
            },
            // 2 players: 8 sheep.
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(2),
            },
            CardEffect::Prerequisite {
                rule: CardRequirement::MaximumPlayers(2),
            },
            CardEffect::AfterAnimalAcquisitionBonusPoints {
                animal: crate::model::Animal::Sheep,
                threshold: 8,
                points: 2,
                food: 0,
            },
            // 3 players: 7 sheep.
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            },
            CardEffect::Prerequisite {
                rule: CardRequirement::MaximumPlayers(3),
            },
            CardEffect::AfterAnimalAcquisitionBonusPoints {
                animal: crate::model::Animal::Sheep,
                threshold: 7,
                points: 2,
                food: 0,
            },
            // 4 players: 6 sheep.
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4),
            },
            CardEffect::Prerequisite {
                rule: CardRequirement::MaximumPlayers(4),
            },
            CardEffect::AfterAnimalAcquisitionBonusPoints {
                animal: crate::model::Animal::Sheep,
                threshold: 6,
                points: 2,
                food: 0,
            },
            // 5 and 6 players: 5 sheep.
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(5),
            },
            CardEffect::AfterAnimalAcquisitionBonusPoints {
                animal: crate::model::Animal::Sheep,
                threshold: 5,
                points: 2,
                food: 0,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::card_definition as registered_definition;

    const ID: &str = "B035";

    #[test]
    fn b035_definition_matches_the_printed_contract_and_auto_registration() {
        let def = card_definition();
        assert_eq!(def.id, ID);
        assert_eq!(def.kind, CardKind::MinorImprovement);
        assert_eq!(def.cost, vec![(Good::Wood, 1)]);
        assert_eq!(def.points, 0);
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(def.use_limit, None);
        // build.rs auto-collection wires the file into all_per_card_definitions
        // and therefore into the default registry and every deal pool.
        assert!(crate::cards::all_per_card_definitions()
            .iter()
            .any(|card| card.id == ID));
        assert_eq!(registered_definition(ID).as_ref(), Some(&def));
    }

    #[test]
    fn b035_has_player_count_guarded_sheep_thresholds() {
        let def = card_definition();
        // Printed table: 9/8/7/6/5/5 or more sheep at 1/2/3/4/5/6 players
        // (data/bga-card-specs/B035.json thresholds_by_player_count).
        let thresholds: [(usize, u32); 6] = [(1, 9), (2, 8), (3, 7), (4, 6), (5, 5), (6, 5)];

        for (players, expected_threshold) in thresholds {
            // Verify through the shared guard grammar instead of hand-rolled
            // windowing: `projected_for_players` reduces the runs to exactly
            // one concrete threshold at game entry, so each player count must
            // leave exactly one sheep bonus with the printed threshold.
            // (The 1-player run is anchored by `MaximumPlayers(1)` alone, so
            // any `MinimumPlayers`-only windowing misses it.)
            let projected = crate::cards::project_effects_for_players(&def.effects, players);
            let thresholds_left: Vec<u32> = projected
                .iter()
                .filter_map(|e| match e {
                    CardEffect::AfterAnimalAcquisitionBonusPoints {
                        animal: crate::model::Animal::Sheep,
                        threshold,
                        ..
                    } => Some(*threshold),
                    _ => None,
                })
                .collect();
            assert_eq!(
                thresholds_left,
                [expected_threshold],
                "B035 should project to exactly one {expected_threshold}-sheep threshold \
                 at {players} player(s)"
            );
        }
    }
}
