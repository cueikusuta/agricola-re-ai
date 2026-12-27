// A010 板張りの小屋 (Wooden Shed) - per-card definition.
// Migrated from band_a.rs (Issue #2791, same per-card mechanism as A099 /
// Issue #2772). Plain line comments only: this file is pulled in via
// `include!` inside a generated `mod` block, where inner doc comments
// (`//!`) fail with E0753.
//
// Minor improvement, cost wood 2 + reed 1, 0 points, prerequisite 「まだ木の家」
// (`HouseIs(Wood)`; the base ledger prerequisite column is the authoritative
// transcription, the same A044/A052 precedent for the spec JSON's empty
// play.prerequisites gap the housing-vocabulary audit recorded as D-1
// §4.4/U-9). The printed body is two permanent passives plus a play-channel
// restriction:
// - the card itself houses 1 person — the D-4 `CardHousingLatch` mechanism
//   (+1 on `Player::card_housing_latches`, counted by `Player::housing_capacity`
//   without changing `rooms()` or room scoring);
// - the owner may no longer renovate — the D-1 `ForbidRenovation` rule at the
//   shared renovation gate (room building stays allowed; the same rule
//   B033 暖炉 uses);
// - 「大きい進歩」アクションでだけ出せる — the play-channel restriction rides
//   `CardRequirement::PlayViaMajorImprovementOnly`, enforced at the play
//   dispatcher's Replace phase, which knows the space the play resolved on.
//   The pre-payment card-play validator defers (documented on the variant);
//   card-GRANTED improvement actions (`played_on_space = None`) stay playable
//   (BGG rules thread #2848763 reading: the restriction rides the
//   "Major Improvement" ACTION, not the physical action space; the 2016
//   Lookout rule book keeps rooms = family capacity and renovation
//   all-or-nothing).
// Spec: data/bga-card-specs/A010.json, tests: data/bga-card-tests/A010.json,
// wiki: agricola.cloudfree.jp/?p=3415.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PassiveRule};
use crate::model::{Good, House};

/// Returns the CardDefinition for A010 板張りの小屋 (Wooden Shed).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A010".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 2), (Good::Reed, 1)],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::PlayViaMajorImprovementOnly,
            },
            CardEffect::Prerequisite {
                rule: CardRequirement::HouseIs(House::Wood),
            },
            CardEffect::Passive {
                rule: PassiveRule::CardHousingLatch,
            },
            CardEffect::Passive {
                rule: PassiveRule::ForbidRenovation,
            },
        ],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    }
}
