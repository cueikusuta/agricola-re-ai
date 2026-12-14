//! Play-time constraint, variable-cost and continuing-penalty cards
//! (t_8614b22b): A020 畝立て鋤, A054 信用貸し, B033 暖炉, B036 ガラスビン,
//! C032 張出便所, D037 彫像, D050 対外援助, E155 空想家.
//!
//! The batch shares one mechanism chapter: dynamic play costs (A020 round
//! rows, B036 family-member scaling) live in `cards::card_costs`; play
//! preconditions (C032 any-player card count, D037 unplayed-rounds vs unused
//! farm spaces) live in `CardRequirement`/the engine's play gate; and the
//! continuing restrictions (B033 no-renovation, D050 rounds 12-14 space ban,
//! E155 conditional family-growth ban) are `PassiveRule`s the engine reads
//! live. A054's per-round payment rides the round-end dispatcher
//! (`EventKind::RoundEnd`, non-harvest rounds only), the same site C084
//! ライ麦飼料 uses.
use super::{Animal, CardDefinition, CardEffect, CardKind, CardRequirement, Good};

/// Cards whose play legality/cost depends on dynamic state, whose on-play
/// effects carry continuing restrictions, or both. All eight stay out of the
/// A/B two-player preset, same as the other band pools.
pub fn verified_play_constraint_cards() -> Vec<CardDefinition> {
    vec![
        // A020 畝立て鋤 (Double-Turn Plow): minor improvement, 0 points.
        // 「このカードを出したとき、すぐに畑2つまで耕せる。（このカードのコスト
        // はラウンド3までは小麦1、ラウンド4か5では小麦1と食料1）」 The printed
        // cost is round-dependent, so `cost` stays empty and the dynamic rows
        // are computed in `card_costs` (grain 1; plus food 1 in rounds 4-5;
        // the text prices nothing after round 5, so the 1-grain base cost
        // applies — recorded in the PR body). The plow is "up to 2": a farm
        // with fewer legal cells still plays the card
        // (`OnPlayPlowUpToFields`). Adjacency mirrors the Farmland action.
        // agricola.cloudfree.jp ?p=3405.
        CardDefinition {
            use_limit: None,
            id: "A020".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayPlowUpToFields {
                fields: 2,
                adjacent: true,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A054 信用貸し (Credit): minor improvement, no cost, 0 points,
        // printed prerequisite "at most 3 occupations". 「このカードを出した
        // とき、すぐに食料5を得る。収穫のない各ラウンドの終わりに、食料1を払う
        // か物乞いマーカー1を受け取らなければならない。」 The round-end
        // payment is forced: pay 1 food when the stock covers it, take a
        // begging marker otherwise (the spec's `otherwise: begging_marker`).
        // agricola.cloudfree.jp ?p=3371.
        CardDefinition {
            use_limit: None,
            id: "A054".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 5,
                },
                CardEffect::RoundEndPayFoodOrBegging { amount: 1 },
                CardEffect::Prerequisite {
                    rule: CardRequirement::MaximumOccupations(3),
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B033 暖炉 (Mantlepiece): minor improvement, 1 stone, -3 points,
        // printed prerequisite 「レンガか石の家」 (clay or stone house; modelled
        // as `HouseAtLeast(Clay)` on the wood < clay < stone ladder).
        // 「このカードを出したときに、すぐにまだ始まっていないラウンド1つにつき
        // 1点ボーナスを得る。その代わり今後改築ができなくなる。」 Rounds not yet
        // started = `14 - round` (the current round is running), granted as
        // bonus points (B132 precedent: `Player::bonus_points`). The
        // renovation ban covers both redevelopment spaces (each of them
        // performs the house renovation in this engine).
        // agricola.cloudfree.jp ?p=3224.
        CardDefinition {
            use_limit: None,
            id: "B033".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Stone, 1)],
            points: -3,
            effects: vec![
                CardEffect::OnPlayGainPointsPerRemainingRound {
                    points_per_round: 1,
                },
                CardEffect::Passive {
                    rule: crate::cards::PassiveRule::NoRenovation,
                },
                CardEffect::Prerequisite {
                    rule: CardRequirement::HouseAtLeast(crate::model::House::Clay),
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B036 ガラスビン (Bottles): minor improvement, 4 points, no printed
        // cost. 「このカードは、家族1人につき［レンガ1＋食料1］を支払うことで
        // 出せる。」 The cost scales with the owner's family size at play
        // time, so `cost` stays empty and `card_costs` adds clay 1 + food 1
        // per family member. Main's spec correction (Issue #715, official
        // appendix: pass-left belongs only to per-deck cards 001-009) keeps
        // this card in the owner's played area (`post_play.destination =
        // played_area`), superseding the stacked branch's pass-left reading.
        // agricola.cloudfree.jp ?p=3221.
        CardDefinition {
            use_limit: None,
            id: "B036".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 4,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C032 張出便所 (Abort Oriel): minor improvement, 2 clay, 3 points,
        // no effects. 「いずれかのプレイヤー（あなたを含む）が自分の前に出して
        // いるカードが5枚以上のとき、このカードを出すことができない。」 The
        // condition spans every player, so it cannot live in
        // `CardRequirement` (which only sees the playing player's own state);
        // the engine's play gate (`engine::c032_play_blocked`) consults the
        // public played-card counts. agricola.cloudfree.jp ?p=3057.
        CardDefinition {
            use_limit: None,
            id: "C032".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Clay, 2)],
            points: 3,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D037 彫像 (Sculpture): minor improvement, 1 stone, 2 points, no
        // effects. 「未使用の農場スペースより未プレイのラウンドが多い場合のみ
        // このカードを出せる。」 Unplayed rounds = `14 - round` (playing in
        // round R leaves rounds R+1..=14), unused farm spaces = empty cells
        // without a stable (`farmyard_all_used`'s complement). Expressed as a
        // `CardRequirement` so `can_play` gates every path.
        // agricola.cloudfree.jp ?p=2884.
        CardDefinition {
            use_limit: None,
            id: "D037".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Stone, 1)],
            points: 2,
            effects: vec![CardEffect::Prerequisite {
                rule: CardRequirement::UnplayedRoundsMoreThanUnusedFarmSpaces,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D050 対外援助 (Foreign Aid): minor improvement, no cost, 0 points.
        // 「このカードを出したとき、すぐに食料6を得る。その代わり、ゲーム終了時
        // までラウンド12から14のアクションスペースを使用できなくなる。」 The
        // ban is the owner's continuing restriction (`PassiveRule::
        // BlockedRounds12to14`); the card stays in the owner's played area so
        // the ban can persist to game end (the spec JSON's
        // `left_neighbor_hand` post-play would strand the ban — deviation
        // recorded in the PR body). agricola.cloudfree.jp ?p=2871.
        CardDefinition {
            use_limit: None,
            id: "D050".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 6,
                },
                CardEffect::Passive {
                    rule: crate::cards::PassiveRule::BlockedRounds12to14,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E155 空想家 (Visionary): occupation, no cost, 0 points.
        // 「このカードをラウンド4かその前に出したならば、石1、野菜1、猪2を得る。
        // あなたはラウンド11まで、他のプレイヤー全員が家族を増やさない限り、
        // 家族を増やすことができない。」 The round-window gains are the
        // round-conditioned `OnPlayGainIfRoundAtMost` /
        // `OnPlayGainAnimalIfRoundAtMost` pair; the growth ban is
        // `BlockedFamilyGrowthUntilRound11`, released early once every other
        // player has grown their family past the starting 2.
        // agricola.cloudfree.jp ?p=2598.
        CardDefinition {
            use_limit: None,
            id: "E155".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGainIfRoundAtMost {
                    max_round: 4,
                    good: Good::Stone,
                    amount: 1,
                },
                CardEffect::OnPlayGainIfRoundAtMost {
                    max_round: 4,
                    good: Good::Vegetable,
                    amount: 1,
                },
                CardEffect::OnPlayGainAnimalIfRoundAtMost {
                    max_round: 4,
                    animal: Animal::Boar,
                    amount: 2,
                },
                CardEffect::Passive {
                    rule: crate::cards::PassiveRule::BlockedFamilyGrowthUntilRound11,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
    ]
}
