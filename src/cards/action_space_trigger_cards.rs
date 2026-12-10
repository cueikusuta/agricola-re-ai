//! Issue #580: action-space trigger cards (added / alternative actions, 25).
//!
//! Cards A095/A115/A149 (A-deck occupations), B015/B026/B087/B108/B128/B131
//! (B-deck minors), C015/C020/C025/C026/C028/C090/C091/C131, D016/D028/D090/
//! D112, E115/E130/E131/E141. Each definition binds the card's printed
//! trigger (action space use, before/after) to the granted sub-action the
//! engine supports; see the per-card comments and the spec JSONs' review.notes
//! for the documented interpretations (e.g. C015/D016 pre-subactions run
//! directly after the space's core action, because the engine applies the
//! core action atomically).

use super::{CardDefinition, CardEffect, CardKind};
use crate::cards::PostPlayDestination;
use crate::model::{Good, Space};

/// 木造の部屋コスト (wooden room cost) 系カードの共通生成ヘルパ。
fn occ(id: &str, cost: Vec<(Good, u32)>, points: i32, effects: Vec<CardEffect>) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
        id: id.into(),
        kind: CardKind::Occupation,
        cost,
        points,
        effects,
    }
}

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

/// Issue #580 の25枚: アクションスペース使用時トリガー（追加/代替アクション）。
pub fn verified_action_space_trigger_cards() -> Vec<CardDefinition> {
    let wood_spaces = vec![Space::Forest, Space::Copse, Space::Grove];
    let plow_spaces = vec![Space::Farmland, Space::Cultivation];
    vec![
        // A095 釣り師 (Angler): 漁（食料2以下）を使うたびに大きい/小さい進歩。
        occ(
            "A095",
            vec![],
            0,
            vec![CardEffect::AfterWorkerSpaceImprovementAction {
                spaces: vec![Space::Fishing],
                must_spend_stone: false,
                cost_discount: 0,
                minor_card_ids: true,
                max_food_gain: Some(2),
            }],
        ),
        // A115 森林官 (Chief Forester): 木材累積スペース → 畑1つだけ種まき。
        occ(
            "A115",
            vec![],
            0,
            vec![CardEffect::AfterWorkerSpaceSow {
                spaces: wood_spaces.clone(),
                gain_grain: 0,
            }],
        ),
        // A149 塗装美術家 (House Artist): 小劇場(=traveling_players) → 部屋建設
        // (1部屋につき葦1安く)。
        occ(
            "A149",
            vec![],
            0,
            vec![CardEffect::AfterWorkerSpaceBuildRooms {
                spaces: vec![Space::TravelingPlayers],
                reed_discount_per_room: 1,
            }],
        ),
        // B015 工作台 (Carpenter's Bench): 木材累積スペース → 獲得木材だけでの
        // 牧場1建設（柵1本無料）。
        minor(
            "B015",
            vec![(Good::Wood, 1)],
            0,
            vec![
                CardEffect::Passive {
                    rule: super::PassiveRule::WoodenRoomCost(2),
                },
                CardEffect::AfterWorkerSpaceBuildFences {
                    spaces: wood_spaces.clone(),
                    free_fences: 1,
                    max_gained_wood: true,
                },
            ],
        ),
        // B026 耕地の垣根 (Agrarian Fences): 穀物活用 → 一方の代わりに柵建設。
        minor(
            "B026",
            vec![],
            0,
            vec![CardEffect::AfterWorkerSpaceBuildFences {
                spaces: vec![Space::GrainUtilization],
                free_fences: 0,
                max_gained_wood: false,
            }],
        ),
        // B087 日雇い農夫 (Cottager): 日雇い労働者 → 部屋建設または改築。
        occ(
            "B087",
            vec![],
            0,
            vec![CardEffect::AfterWorkerSpaceBuildRoomOrRenovate {
                spaces: vec![Space::DayLaborer],
            }],
        ),
        // B108 かまど焚き (Oven Firing Boy): 木材累積スペース → パン焼き。
        occ(
            "B108",
            vec![],
            0,
            vec![CardEffect::AfterWorkerSpaceBakeBread {
                spaces: wood_spaces.clone(),
                any_accumulation: false,
            }],
        ),
        // B128 配管工 (Plumber): 大きい進歩 → レンガ/石材2安く改築。
        occ(
            "B128",
            vec![],
            0,
            vec![CardEffect::AfterWorkerSpaceRenovateDiscount {
                spaces: vec![Space::MajorImprovement],
                discount_amount: 2,
            }],
        ),
        // B131 装備品揃え (Equipper): 木材累積スペース → 小さい進歩1枚。
        occ(
            "B131",
            vec![],
            0,
            vec![CardEffect::AfterWorkerSpaceImprovementAction {
                spaces: wood_spaces.clone(),
                must_spend_stone: false,
                cost_discount: 0,
                minor_card_ids: true,
                max_food_gain: None,
            }],
        ),
        // C015 猟師の囲い (Trellis): 猪市場 → 柵建設（通常コスト）。
        minor(
            "C015",
            vec![],
            0,
            vec![CardEffect::AfterWorkerSpaceBuildFences {
                spaces: vec![Space::PigMarket],
                free_fences: 0,
                max_gained_wood: false,
            }],
        ),
        // C020 もぐら鋤 (Mole Plow): 農地/耕作 → 追加で畑1耕す。
        minor(
            "C020",
            vec![(Good::Wood, 3), (Good::Food, 1)],
            0,
            vec![CardEffect::AfterWorkerSpacePlowFields {
                spaces: plow_spaces.clone(),
                amount: 1,
                food_cost: 0,
                first_person_only: false,
                once_per_game: false,
            }],
        ),
        // C025 蒸気機械 (Steam Machine): 累積スペース全般 → パン焼き。
        minor(
            "C025",
            vec![],
            1,
            vec![CardEffect::AfterWorkerSpaceBakeBread {
                spaces: vec![],
                any_accumulation: true,
            }],
        ),
        // C026 脱穀棒 (Flail): 出したとき食料2 + 農地/耕作 → パン焼き。
        minor(
            "C026",
            vec![],
            0,
            vec![
                CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 2,
                },
                CardEffect::AfterWorkerSpaceBakeBread {
                    spaces: plow_spaces.clone(),
                    any_accumulation: false,
                },
            ],
        ),
        // C028 教師机 (Teacher's Desk): 大きい進歩/家の建て直し → 食料1で職業。
        minor(
            "C028",
            vec![],
            0,
            vec![CardEffect::AfterWorkerSpacePlayOccupation {
                spaces: vec![Space::MajorImprovement, Space::HouseRedevelopment],
                food_cost: 1,
                require_lessons_occupied: false,
                only_last_person: false,
            }],
        ),
        // C090 畑番 (Field Watchman): 小麦の種 → 追加で畑1耕す。
        occ(
            "C090",
            vec![],
            0,
            vec![CardEffect::AfterWorkerSpacePlowFields {
                spaces: vec![Space::GrainSeeds],
                amount: 1,
                food_cost: 0,
                first_person_only: false,
                once_per_game: false,
            }],
        ),
        // C091 耕作の英雄 (Plow Hero): ラウンド1人目 + 農地/耕作 → 食料1で畑1。
        occ(
            "C091",
            vec![],
            0,
            vec![CardEffect::AfterWorkerSpacePlowFields {
                spaces: plow_spaces.clone(),
                amount: 1,
                food_cost: 1,
                first_person_only: true,
                once_per_game: false,
            }],
        ),
        // C131 個人教師 (Private Teacher): 授業スペース占有中 + 小麦の種 →
        // 食料1で職業。
        occ(
            "C131",
            vec![],
            0,
            vec![CardEffect::AfterWorkerSpacePlayOccupation {
                spaces: vec![Space::GrainSeeds],
                food_cost: 1,
                require_lessons_occupied: true,
                only_last_person: false,
            }],
        ),
        // D016 木製ホエイ桶 (Wooden Whey Bucket): 羊/牛市場 → 厩1建設
        // (羊=木材1、牛=無料)。
        minor(
            "D016",
            vec![],
            0,
            vec![
                CardEffect::AfterWorkerSpaceBuildStable {
                    spaces: vec![Space::SheepMarket],
                    min_wood: 0,
                    wood_cost: 1,
                },
                CardEffect::AfterWorkerSpaceBuildStable {
                    spaces: vec![Space::CattleMarket],
                    min_wood: 0,
                    wood_cost: 0,
                },
            ],
        ),
        // D028 書き机 (Writing Desk): 授業 → 食料2で職業。
        minor(
            "D028",
            vec![],
            0,
            vec![CardEffect::AfterWorkerSpacePlayOccupation {
                spaces: vec![Space::Lessons, Space::ExtraLessons],
                food_cost: 2,
                require_lessons_occupied: false,
                only_last_person: false,
            }],
        ),
        // D090 鋤鍛冶 (Plow Maker): 農地/耕作 → 食料1で追加耕作。
        occ(
            "D090",
            vec![],
            0,
            vec![CardEffect::AfterWorkerSpacePlowFields {
                spaces: plow_spaces.clone(),
                amount: 1,
                food_cost: 1,
                first_person_only: false,
                once_per_game: false,
            }],
        ),
        // D112 若い農夫 (Young Farmer): 大きい進歩 → 小麦1獲得後に種まき。
        occ(
            "D112",
            vec![],
            0,
            vec![CardEffect::AfterWorkerSpaceSow {
                spaces: vec![Space::MajorImprovement],
                gain_grain: 1,
            }],
        ),
        // E115 種の下僕 (Seed Servant): 小麦の種 → パン焼き、野菜の種 → 種まき。
        occ(
            "E115",
            vec![],
            0,
            vec![
                CardEffect::AfterWorkerSpaceBakeBread {
                    spaces: vec![Space::GrainSeeds],
                    any_accumulation: false,
                },
                CardEffect::AfterWorkerSpaceSow {
                    spaces: vec![Space::VegetableSeeds],
                    gain_grain: 0,
                },
            ],
        ),
        // E130 やり手 (Overachiever): 子供がほしい → 進歩1建設/出す（任意資材1安）。
        occ(
            "E130",
            vec![],
            0,
            vec![CardEffect::AfterWorkerSpaceImprovementAction {
                spaces: vec![Space::FamilyGrowthWithRoom],
                must_spend_stone: false,
                cost_discount: 1,
                minor_card_ids: true,
                max_food_gain: None,
            }],
        ),
        // E131 市場長 (Market Master): ラウンド最後の人物が小劇場 → 食料1で職業。
        occ(
            "E131",
            vec![],
            0,
            vec![CardEffect::AfterWorkerSpacePlayOccupation {
                spaces: vec![Space::TravelingPlayers],
                food_cost: 1,
                require_lessons_occupied: false,
                only_last_person: true,
            }],
        ),
        // E141 野菜販売人 (Vegetable Vendor): 大きい進歩 → 野菜1、野菜の種 →
        // 大きい/小さい進歩。
        occ(
            "E141",
            vec![],
            0,
            vec![
                CardEffect::AfterWorkerGain {
                    space: Space::MajorImprovement,
                    good: Good::Vegetable,
                    amount: 1,
                },
                CardEffect::AfterWorkerSpaceImprovementAction {
                    spaces: vec![Space::VegetableSeeds],
                    must_spend_stone: false,
                    cost_discount: 0,
                    minor_card_ids: true,
                    max_food_gain: None,
                },
            ],
        ),
    ]
}
