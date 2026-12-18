//! A-deck after_worker_space simple gain cards (A015/A018/A021/A023/A024/A056).
//! Ported from the deleted monolithic `src/cards.rs` into the module
//! layout main adopted; definitions and helpers are unchanged apart from
//! the `post_play` field main's `CardDefinition` now requires.
use super::{CardDefinition, CardEffect, CardKind, CardRequirement, PassiveRule};
use crate::cards::PostPlayDestination;
use crate::model::{Good, Space};

/// Aデッキ after_worker_space カード 6枚 (A015/A018/A021/A023/A024/A056)。
/// 全て MinorImprovement で、ワーカー配置後に特定スペース使用時に発動する効果を持つ。
pub fn verified_after_worker_space_cards() -> Vec<CardDefinition> {
    fn minor(
        id: &str,
        cost: Vec<(Good, u32)>,
        points: i32,
        effects: Vec<CardEffect>,
    ) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
            id: id.into(),
            kind: CardKind::MinorImprovement,
            cost,
            points,
            effects,
        }
    }

    vec![
        // A015 大工の手斧 (Carpenter's Axe)
        // Cost: 1 wood. After using Forest/Copse/Grove with 7+ wood in supply: optionally build 1 stable for 1 wood.
        minor(
            "A015",
            vec![(Good::Wood, 1)],
            0,
            vec![CardEffect::AfterWorkerSpaceBuildStable {
                spaces: vec![Space::Forest, Space::Copse, Space::Grove],
                min_wood: 7,
                wood_cost: 1,
            }],
        ),
        // A018 車輪鋤 (Wheel Plow)
        // Cost: 2 wood. Prerequisite: 2+ occupations. Once per game: when the
        // first person of the round uses Farmland or Cultivation, plow 2
        // fields.
        //
        // The prerequisite comes from the base ledger `prerequisite` column
        // ("職業2") for A018, which is the authoritative transcription; the
        // spec JSON's empty list was the spec-side gap that the printed-text
        // audit (PR #738) reported. `MinimumOccupations(2)` mirrors the code
        // shape A024 (also 条件「職業2」) already uses.
        minor(
            "A018",
            vec![(Good::Wood, 2)],
            0,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::AfterWorkerSpacePlowFields {
                    spaces: vec![Space::Farmland, Space::Cultivation],
                    amount: 2,
                },
            ],
        ),
        // A021 家族向け住宅 (Family Friendly Home)
        // Cost: 0. Prerequisite: 1+ occupation. After using Build Rooms while rooms > people: Family Growth + 1 food.
        // Note: Build Rooms is Space::FarmExpansion (not FamilyGrowthWithRoom).
        minor(
            "A021",
            vec![],
            0,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1),
                },
                CardEffect::AfterWorkerSpaceFamilyGrowth {
                    space: Space::FarmExpansion,
                    food_amount: 1,
                },
            ],
        ),
        // A023 採石事業所 (Stone Company)
        // Cost: 2 clay + 1 reed. After using Western/Eastern Quarry: Improvement action that must spend 1+ stone.
        minor(
            "A023",
            vec![(Good::Clay, 2), (Good::Reed, 1)],
            1,
            vec![CardEffect::AfterWorkerSpaceImprovementAction {
                spaces: vec![Space::WesternQuarry, Space::EasternQuarry],
                must_spend_stone: true,
            }],
        ),
        // A024 脱穀板 (Threshing Board)
        // Cost: 1 wood. Prerequisite: 2+ occupations. After using Farmland or Cultivation: additional Bake Bread action.
        minor(
            "A024",
            vec![(Good::Wood, 1)],
            1,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::AfterWorkerSpaceBakeBread {
                    spaces: vec![Space::Farmland, Space::Cultivation],
                },
            ],
        ),
        // E017 地ならし鋤 (Skimmer Plow)
        // Cost: 1 wood. Prerequisite: 2+ occupations.
        // 1. Every use of Farmland/Cultivation may plow 1 EXTRA field, i.e.
        //    2 fields instead of the default 1 -> the generic `PlowField`
        //    vocabulary with an `AfterWorkerSpaces` trigger (the form the
        //    old branch's `AfterWorkerSpaceOptionalPlow` took on main),
        //    where `amount` counts the additional fields.
        // 2. Every sow by the owner starts each field's crop stack 1 good
        //    lower (grain 3 -> 2, vegetable 2 -> 1) -> the new
        //    `PassiveRule::SowFieldGoodsReduction` rule, applied through
        //    `Player::sow_yield_delta`; the 1-good sowing payment is
        //    unchanged.
        minor(
            "E017",
            vec![(Good::Wood, 1)],
            0,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::PlowField {
                    trigger: crate::cards::PlowFieldTrigger::AfterWorkerSpaces {
                        spaces: vec![Space::Farmland, Space::Cultivation],
                    },
                    amount: 1,
                    optional: true,
                    once_per_game: false,
                    cost: None,
                },
                CardEffect::Passive {
                    rule: PassiveRule::SowFieldGoodsReduction { per_field: 1 },
                },
            ],
        ),
        // A056 かご (Basket): cost 1 reed, 0 points. After using a wood
        // accumulation space (Forest/Copse/Grove), the owner MAY exchange
        // 2 wood for 3 food, and the exchanged wood is placed onto that
        // accumulation space (spec `return_to: accumulation_space`,
        // data/bga-card-specs/A056.json; contract A056-normal asserts
        // wood_delta -2 / food_delta +3 / space_wood_delta +2).
        // Each of the three wood spaces is one `AfterWorkerOptionalExchange`
        // effect, the same row pattern B017 森林鋤 uses for its three wood
        // spaces. The A056-specific `return_to: accumulation_space` half is
        // resolved by the dedicated ("A056", "optional_exchange") arm in
        // `apply_after_worker_optional_decision` (src/card_events/worker.rs);
        // the shared B063 味見 arm pays to the supply only and is unchanged.
        minor(
            "A056",
            vec![(Good::Reed, 1)],
            0,
            vec![
                CardEffect::AfterWorkerOptionalExchange {
                    space: Space::Forest,
                    give: Good::Wood,
                    give_amount: 2,
                    receive: Good::Food,
                    receive_amount: 3,
                },
                CardEffect::AfterWorkerOptionalExchange {
                    space: Space::Copse,
                    give: Good::Wood,
                    give_amount: 2,
                    receive: Good::Food,
                    receive_amount: 3,
                },
                CardEffect::AfterWorkerOptionalExchange {
                    space: Space::Grove,
                    give: Good::Wood,
                    give_amount: 2,
                    receive: Good::Food,
                    receive_amount: 3,
                },
            ],
        ),
    ]
}
