//! A-deck band card definitions.
use super::{
    AccumulationCountMode, AccumulationMatcher, AllPlayerScoreBonusRule, CardDefinition,
    CardEffect, CardKind, CardRequirement, CountKind, FeedingExchangeOption, HarvestFieldRule,
    PassiveRule, RenovateCost, RoundFilter, ScoreBonusRule,
};
use crate::model::{Animal, CostSubstitutionScope, Crop, Good, House, Improvement, Space};

/// A-deck band 070-120 cards whose printed effects are fully expressible with
/// the current typed effect vocabulary (BGA Agricola card wiki; A099 p=3326,
/// A101 p=3324, A106 p=3319, A117 p=3308, A155 p=3270). Kept out of the A/B two-player
/// preset, same as the C/D/E band pools.
pub fn verified_band_a_cards() -> Vec<CardDefinition> {
    let gain = |space: Space, good: Good, amount: u32| CardEffect::AfterWorkerGain {
        space,
        good,
        amount,
    };
    vec![
        // A007 awards one good per growing field, then travels left.
        CardDefinition {
            use_limit: None,
            id: "A007".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGainPerCount {
                    count_kind: CountKind::GrowingCropFields(Crop::Grain),
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::OnPlayGainPerCount {
                    count_kind: CountKind::GrowingCropFields(Crop::Vegetable),
                    good: Good::Grain,
                    amount: 1,
                },
            ],
            post_play: super::PostPlayDestination::LeftNeighborHand,
        },
        // A091 焼畑農家 (Shifting Cultivator): occupation, no cost, 0 points.
        // Each use of a wood accumulation space (Forest/Copse, plus Grove
        // in 3-4 player games where that space exists) may pay 3 food to
        // plow 1 additional field, via the shared `PlowField` mechanism
        // (same family as B090/B091/C020); the food is charged only when
        // the player accepts the plow decision. Spec:
        // data/bga-card-specs/A091.json; BGA wiki agricola.cloudfree.jp ?p=3334.
        CardDefinition {
            use_limit: None,
            id: "A091".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::PlowField {
                trigger: crate::cards::PlowFieldTrigger::AfterWorkerSpaces {
                    spaces: vec![Space::Forest, Space::Copse, Space::Grove],
                },
                amount: 1,
                optional: true,
                once_per_game: false,
                cost: Some((Good::Food, 3)),
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A020 畝立て鋤 (Double-Turn Plow): experimental pool only.
        CardDefinition {
            use_limit: None,
            id: "A020".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Grain, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::RoundIn(RoundFilter::range(1, 5)),
                },
                CardEffect::AdditionalPlayCostInRounds {
                    rounds: RoundFilter::range(4, 5),
                    goods: vec![(Good::Food, 1)],
                },
                CardEffect::OnPlayPlowUpTo {
                    maximum: 2,
                    sites: None,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "A124".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::BeforeWorkerGainIfRevealedInRounds {
                rounds: vec![5, 6, 7],
                good: Good::Stone,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A057 搾乳施設 (Milking Parlor): only each species' highest satisfied tier.
        CardDefinition {
            use_limit: None,
            id: "A057".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 2)],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumUnusedFarmSpaces(4),
                },
                CardEffect::OnPlayGainByAnimalTiers {
                    animal: Animal::Sheep,
                    good: Good::Food,
                    tiers: vec![(1, 2), (3, 3), (4, 4)],
                },
                CardEffect::OnPlayGainByAnimalTiers {
                    animal: Animal::Cattle,
                    good: Good::Food,
                    tiers: vec![(1, 2), (2, 3), (3, 4)],
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A031 担保 (Debt Security), data/bga-card-specs/A031.json.
        CardDefinition {
            use_limit: None,
            id: "A031".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 2)],
            points: 0,
            effects: vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::MajorImprovementsCappedByUnusedSpaces,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A013 改築事業所 (Renovation Company): minor improvement, cost 4 wood,
        // prerequisites: wooden house + exactly 2 rooms, 0 points. On play,
        // gain 3 clay; immediately afterward, may renovate without paying any
        // building resources. Spec: data/bga-card-specs/A013.json,
        // tests: data/bga-card-tests/A013.json, wiki: agricola.cloudfree.jp/?p=3412.
        CardDefinition {
            use_limit: None,
            id: "A013".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 4)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::HouseIs(House::Wood),
                },
                CardEffect::Prerequisite {
                    rule: CardRequirement::ExactRoomCount(2),
                },
                CardEffect::OnPlayGain {
                    good: Good::Clay,
                    amount: 3,
                },
                CardEffect::OnPlayRenovate {
                    cost: RenovateCost::FreeBuildingResources,
                    optional: true,
                    target_house: None,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A014 大工の金槌: discount the combined price when one action builds two rooms or more.
        CardDefinition {
            use_limit: None,
            id: "A014".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::Passive {
                rule: PassiveRule::CarpentersHammer,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A016 踏み粘土 (Rammed Clay): no cost, 0 points; on play gain 1 clay,
        // and when building fences clay may be paid instead of wood (1-for-1,
        // mixed wood+clay permitted). Spec: data/bga-card-specs/A016.json.
        CardDefinition {
            use_limit: None,
            id: "A016".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGain {
                    good: Good::Clay,
                    amount: 1,
                },
                CardEffect::Passive {
                    rule: PassiveRule::SubstituteCost {
                        scope: CostSubstitutionScope::FenceBuilding,
                        material_from: Good::Wood,
                        material_to: Good::Clay,
                        max_per_action: None,
                    },
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A099 放牧人 (Fellow Grazer): 2 bonus points per pasture covering at
        // least 3 farm cells at scoring time.
        CardDefinition {
            use_limit: None,
            id: "A099".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::LargePastures,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A101 調理器具商 (Cookery Outfitter): 1 bonus point per cooking
        // improvement at scoring time.
        CardDefinition {
            use_limit: None,
            id: "A101".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::CookingImprovements,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A104 木材収穫者 (Wood Harvester): each harvest field phase, 1 wood
        // per wood accumulation space (Space::accumulation() is Good::Wood:
        // Forest/Copse/Grove) holding exactly 2 wood, and 1 food per such
        // space holding 3 or more. The counts come from the public
        // accumulation map threaded read-only into the harvest dispatcher;
        // nothing is consumed. Spec: data/bga-card-specs/A104.json
        // (wood_accumulation_spaces_with_exactly_2 / ..._at_least_3),
        // cost/prereq none, 0 points.
        CardDefinition {
            use_limit: None,
            id: "A104".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::WoodAccumExactlyTwo,
                    good: Good::Wood,
                    amount: 1,
                },
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::WoodAccumThreeOrMore,
                    good: Good::Food,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A105 猫車押し (Barrow Pusher): 1 clay and 1 food per new field tile,
        // not per action and not for a card that merely functions as a field.
        CardDefinition {
            use_limit: None,
            id: "A105".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::Passive {
                rule: crate::cards::PassiveRule::OwnFieldGain(
                    crate::field_sow_special_ops::AfterFieldGainedRule::a105_barrow_pusher(),
                ),
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A106 液肥散布人 (Slurry Spreader): per field whose last grain is
        // harvested this field phase 2 food, per field whose last vegetable
        // is harvested 1 food.
        CardDefinition {
            use_limit: None,
            id: "A106".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::LastGrainTaken,
                    good: Good::Food,
                    amount: 2,
                },
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::LastVegetableTaken,
                    good: Good::Food,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A112 大鎌使い (Scythe Worker): gain 1 grain when playing this card;
        // in each field phase gain 1 extra grain per growing grain field (the
        // dispatcher runs before crops are removed, so the count equals the
        // grain the fields yield this phase). Spec: data/bga-card-specs/
        // A112.json (on_play grain 1 + harvest_field_phase grain per grain
        // field), cost/prereq none, 0 points.
        CardDefinition {
            use_limit: None,
            id: "A112".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGain {
                    good: Good::Grain,
                    amount: 1,
                },
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::GrainFieldsGrowing,
                    good: Good::Grain,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A114 季節労働者: the existing rule owns the inclusive round-6
        // boundary and the default grain option (Issue #759, BGA wiki p=3311).
        CardDefinition {
            use_limit: None,
            id: "A114".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerRoundGatedGain {
                rule: crate::vocab_ext_ops::RoundGatedGainRule::a114_seasonal_worker(),
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A117 木材調達人 (Wood Carrier): 1 wood per improvement already in
        // front of the owner when playing this card.
        CardDefinition {
            use_limit: None,
            id: "A117".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayGainPerImprovementPlayed {
                good: Good::Wood,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A155 奇術師 (Conjurer): after worker placed on traveling_players,
        // gain 1 wood and 1 grain. Only available at 4 players.
        CardDefinition {
            use_limit: None,
            id: "A155".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                gain(Space::TravelingPlayers, Good::Wood, 1),
                gain(Space::TravelingPlayers, Good::Grain, 1),
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A109 小商人 (Small Trader): when an improvement is played from hand
        // via a Major or Minor Improvement action, gain 3 food.
        CardDefinition {
            use_limit: None,
            id: "A109".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterImprovementPlayedGain {
                good: Good::Food,
                amount: 3,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A153 豚持ち (Pig Owner): after any animal acquisition, if the owner
        // has at least 5 wild boars, +3 bonus points. Once per game.
        // Spec eligibility (data/bga-card-specs/A153.json) is 4 players only;
        // encoded as `MinimumPlayers(4)`, the same pattern A155/A143 use.
        CardDefinition {
            use_limit: None,
            id: "A153".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterAnimalAcquisitionBonusPoints {
                    animal: Animal::Boar,
                    threshold: 5,
                    points: 3,
                    food: 0,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A008 食材かご (Food Basket): cost 1 reed; prerequisites 2 occupations and
        // 2 improvements in front; on play gain 1 grain and 1 vegetable, then
        // pass the card to the left neighbour's hand (spec post_play.destination
        // = left_neighbor_hand).
        CardDefinition {
            use_limit: None,
            id: "A008".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Reed, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumImprovements(2),
                },
                CardEffect::OnPlayGain {
                    good: Good::Grain,
                    amount: 1,
                },
                CardEffect::OnPlayGain {
                    good: Good::Vegetable,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::LeftNeighborHand,
        },
        // A139 窪地のみはり (Hollow Warden), data/bga-card-specs/A139.json.
        CardDefinition {
            use_limit: None,
            id: "A139".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::OnPlayBuildFireplace,
                gain(Space::Hollow, Good::Food, 1),
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A140 ショベル運搬人 (Shovel Bearer): after using ClayPit, food equal
        // to the clay left on Hollow; after using Hollow, food equal to the
        // clay left on ClayPit (the printed card pays the OTHER accumulation's
        // clay count; agricola.cloudfree.jp ?p=3285). The amount is dynamic,
        // read from the public accumulations at resolution time. Only
        // available at 3+ players.
        CardDefinition {
            use_limit: None,
            id: "A140".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::AfterWorkerGainOtherAccumulationFood {
                    space: Space::ClayPit,
                    good: Good::Food,
                },
                CardEffect::AfterWorkerGainOtherAccumulationFood {
                    space: Space::Hollow,
                    good: Good::Food,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A137 川辺の羊飼い (Riverside Shepherd): whenever the owner uses the
        // Sheep Market or the Reed Bank, they may take 1 item from the OTHER
        // space — 1 reed from the Reed Bank (Sheep Market use) or 1 sheep from
        // the Sheep Market (Reed Bank use). The printed specification is
        // `optional: true` / `decision_owner: owner`, and A-deck card 127-147
        // is a 3-4 player card under the 2016 Consul Dirigens rules (the ledger
        // `eligible_2/3/4` columns read no/yes/yes). Cost, prerequisite and
        // printed points are none/none/0 (data/bga-card-specs/A137.json).
        CardDefinition {
            use_limit: None,
            id: "A137".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::AfterWorkerOptionalTakeOtherAccumulation {
                    sheep_market: Space::SheepMarket,
                    reed_bank: Space::ReedBank,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A161 菜園の世話人 (Patch Caretaker): each time the owner uses an
        // accumulation space, gain 1 vegetable if they already used an
        // accumulation space for the same good earlier this work phase. The
        // 2016 Consul Dirigens eligibility rule makes A161 a 4-player card;
        // cost, prerequisite, and printed points are none/none/0.
        CardDefinition {
            use_limit: None,
            id: "A161".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed {
                    good: Good::Vegetable,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A065 ペレット種子 (Seed Pellets): minor improvement, no cost,
        // 0 points, and a prerequisite of at least 3 fields (ledger prerequisite
        // column; printed effect is transcribed in the card-text column). Before
        // each unconditional Sow, gain 1 grain so it can pay for that same action.
        CardDefinition {
            use_limit: None,
            id: "A065".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumFields(3),
                },
                CardEffect::AfterSowGain {
                    good: Good::Grain,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A079 園芸用くわ (Garden Hoe): cost 1 wood, no prerequisites,
        // 0 points. After each unconditional Sow action that plants a
        // vegetable in at least one field, gain 1 clay + 1 stone
        // (ledger card_text; spec data/bga-card-specs/A079.json:
        // `sow_unconditional` + `vegetables_planted` min 1, once per
        // action). Fires from the shared after-sow dispatcher
        // (`EventKind::AfterSow`) on the rich `SowPayload`, so restricted
        // card-granted sows and grain-only sows never qualify.
        CardDefinition {
            use_limit: None,
            id: "A079".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::AfterSowGainIfVegetableSown {
                gains: vec![(Good::Clay, 1), (Good::Stone, 1)],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A135 家畜官 (Animal Reeve): on play, gain wood based on remaining
        // rounds (1->1, 3->2, 6->3, 9->4); at scoring, 1/3/5 points for
        // 2+/3+/4+ of EACH animal type (sheep, boar, cattle). Only available
        // at 3+ players (MinimumPlayers(3) guard).
        CardDefinition {
            use_limit: None,
            id: "A135".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::OnPlayGainIfRemainingRounds {
                    remaining_rounds: 1,
                    good: Good::Wood,
                    amount: 1,
                },
                CardEffect::OnPlayGainIfRemainingRounds {
                    remaining_rounds: 3,
                    good: Good::Wood,
                    amount: 2,
                },
                CardEffect::OnPlayGainIfRemainingRounds {
                    remaining_rounds: 6,
                    good: Good::Wood,
                    amount: 3,
                },
                CardEffect::OnPlayGainIfRemainingRounds {
                    remaining_rounds: 9,
                    good: Good::Wood,
                    amount: 4,
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::AllAnimalThresholds,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A136 監督官 (Drudgery Reeve): on play, gain wood for the highest
        // unstarted-rounds tier (3/6/9 -> 2/3/4, cumulative "at least" tiers,
        // nothing below 3); at scoring, EACH player with 1+/2+/3+ of every
        // building resource (wood, clay, reed, stone) gets 1/3/5 bonus points
        // (highest reached tier only). Only available at 3+ players
        // (MinimumPlayers(3) guard).
        CardDefinition {
            use_limit: None,
            id: "A136".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::OnPlayGainByRemainingRounds {
                    good: Good::Wood,
                    rows: vec![(3, 2), (6, 3), (9, 4)],
                },
                CardEffect::AllPlayerEndGameBonus {
                    rule: AllPlayerScoreBonusRule::AllBuildingResourcesThresholds,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A095 釣り師 (Angler): an occupation with no cost, no prerequisite and
        // 0 printed points. Each time the owner uses the Fishing accumulation
        // space while it holds at most 2 food, they get a "Major or Minor
        // Improvement" action afterwards. The count is the PRE-placement pile
        // (spec `snapshot: before_event`, `docs/bga-card-effect-vocabulary.md`
        // `accumulation_at_most`): the ordinary Fishing action takes the food
        // away, so a post-action count would always read 0. The granted action
        // is not optional (spec `optional: false`), and it is an ordinary
        // improvement action: the owner either buys a market major at its
        // price or plays a minor from hand at its price.
        CardDefinition {
            use_limit: None,
            id: "A095".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::AfterWorkerAccumulationAtMostGrantImprovementAction {
                    space: Space::Fishing,
                    max_food: 2,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A115 森林官 (Chief Forester): cost none, no prerequisites, 0 points.
        // After using EACH wood accumulation space (Forest / Copse / Grove,
        // the same set A015/A052 enumerate), the owner gets ONE additional
        // "Sow" action for exactly 1 field (printed: 木材の累積スペースを使う
        // たびに、その後に追加で、畑1つにだけ「種をまく」アクションを得る).
        // Spec `optional: false` makes the granted action mandatory, but it
        // is still a normal sow: the handler offers only payable (field,
        // crop) plantings and resolves without pausing when none exist. The
        // spec's `every_use` frequency means no once-per-game/per-round
        // counter: every wood-space placement offers the sow again.
        CardDefinition {
            use_limit: None,
            id: "A115".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerSpaceSowOneField {
                spaces: vec![Space::Forest, Space::Copse, Space::Grove],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A066 餌皿 (Feeding Dish): cost 1 wood, no prerequisites, 0 points.
        // After using a sheep/pig/cattle market while already keeping that
        // animal type, gain 1 grain. Snapshot is after_event: animals taken
        // at that same market count. One variant per market fixes the
        // space→animal mapping; the effect targets the card owner only.
        CardDefinition {
            use_limit: None,
            id: "A066".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::AfterWorkerGainIfOwnsAnimal {
                    space: Space::SheepMarket,
                    animal: Animal::Sheep,
                    good: Good::Grain,
                    amount: 1,
                },
                CardEffect::AfterWorkerGainIfOwnsAnimal {
                    space: Space::PigMarket,
                    animal: Animal::Boar,
                    good: Good::Grain,
                    amount: 1,
                },
                CardEffect::AfterWorkerGainIfOwnsAnimal {
                    space: Space::CattleMarket,
                    animal: Animal::Cattle,
                    good: Good::Grain,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A052 手投げ斧 (Throwing Axe): cost 1 wood, prerequisite
        // 「ラウンド7またはその後に出す」 (play in round 7 or later), 0 points.
        // After using a wood accumulation space (Forest/Copse/Grove) while the
        // Pig Market holds at least 1 boar, gain 2 food. One effect per space
        // fixes the space gate; the handler reads the animal-market ledger
        // (pig_market) threaded through DispatchContext by the after-worker
        // dispatcher. Available at all player counts.
        //
        // The round gate is the same `MinimumRound` A-side/B-side minors use
        // (B051 採掘シャベル, 条件「ラウンド7〜」); `can_play` evaluates it
        // against the current round. The spec JSON's empty prerequisite list
        // was the spec-side gap the printed-text audit (PR #738) reported.
        CardDefinition {
            use_limit: None,
            id: "A052".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumRound(7),
                },
                CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast {
                    space: Space::Forest,
                    accumulation: Space::PigMarket,
                    min: 1,
                    good: Good::Food,
                    amount: 2,
                },
                CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast {
                    space: Space::Copse,
                    accumulation: Space::PigMarket,
                    min: 1,
                    good: Good::Food,
                    amount: 2,
                },
                CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast {
                    space: Space::Grove,
                    accumulation: Space::PigMarket,
                    min: 1,
                    good: Good::Food,
                    amount: 2,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A108 キノコ探し (Mushroom Collector): occupation, no cost, no
        // prerequisites, 0 points. Whenever the owner uses a wood accumulation
        // space (Forest/Copse/Grove), immediately afterwards they MAY exchange
        // 1 wood for 2 food; the exchanged wood is placed back onto that action
        // space (spec `return_to: accumulation_space`,
        // data/bga-card-specs/A108.json, tests data/bga-card-tests/A108.json).
        // One effect per space fixes the space gate (the A052 pattern); the
        // exchange itself rides the shared `AfterWorkerOptionalExchange`
        // pause (B063/C126 vocabulary) and the A108-specific resolution arm
        // in `apply_after_worker_optional_decision` returns the paid wood to
        // the used accumulation space. Available at all player counts.
        CardDefinition {
            use_limit: None,
            id: "A108".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::AfterWorkerOptionalExchange {
                    space: Space::Forest,
                    give: Good::Wood,
                    give_amount: 1,
                    receive: Good::Food,
                    receive_amount: 2,
                },
                CardEffect::AfterWorkerOptionalExchange {
                    space: Space::Copse,
                    give: Good::Wood,
                    give_amount: 1,
                    receive: Good::Food,
                    receive_amount: 2,
                },
                CardEffect::AfterWorkerOptionalExchange {
                    space: Space::Grove,
                    give: Good::Wood,
                    give_amount: 1,
                    receive: Good::Food,
                    receive_amount: 2,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A068 アスパラガスの贈り物 (Asparagus Gift): no cost, no bonus points.
        // Play precondition: at least one empty (plowed, unplanted, stoneless)
        // field. Each time the owner builds a number of fences equal to or
        // greater than the current round, gain 1 vegetable. The printed
        // number is the count built by that fence-building action (not the
        // standing fence total), and the trigger is the fence build itself:
        // Fencing and FarmRedevelopment fence building both fire
        // (spec data/bga-card-specs/A068.json).
        CardDefinition {
            use_limit: None,
            id: "A068".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumEmptyFields(1),
                },
                CardEffect::AfterWorkerGainIfFencesAtLeastRound {
                    space: Space::Fencing,
                    good: Good::Vegetable,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A069 大温室 (Large Greenhouse): cost 2 wood, requires 2 occupations,
        // and awards no printed points. On play, schedule one vegetable at
        // offsets +4/+7/+9; the shared round-space collector pays each live
        // marker at its round start, while rounds beyond 14 are discarded.
        CardDefinition {
            use_limit: None,
            id: "A069".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 2)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::Offsets(vec![4, 7, 9]),
                    payloads: vec![crate::model::RoundSpacePayload::Good {
                        good: Good::Vegetable,
                        amount: 1,
                    }],
                    action: None,
                    from_supply: false,
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A071 掘り返しシャベル (Clearing Spade): minor improvement, cost 1
        // wood, 0 printed points. Anytime free action (V10): move 1 crop from
        // a field with at least 2 crops onto an empty field (the move counts
        // as neither sowing nor harvesting). Kept out of
        // `verified_basic_card_set` like the other band cards. Current engine
        // windows expose this only in the active player's pre-work window;
        // the printed anytime timing remains unresolved in the spec until the
        // shared window model supports other turns and harvest phases.
        // Spec: data/bga-card-specs/A071.json; BGA wiki
        // agricola.cloudfree.jp ?p=3354; ledger printed text: いつでも、
        // 農作物が2つ以上ある畑から農作物を1つ、空いている畑に移すことが
        // できる（これは種まきや収穫とはみなさない）。
        CardDefinition {
            use_limit: None,
            id: "A071".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::Anytime(crate::cards::AnytimeSpec {
                allowed_windows: vec![crate::cards::AnytimeWindowKind::OwnTurnBeforeWork],
                frequency: crate::cards::AnytimeFrequency::Unlimited,
                commit_boundary: crate::cards::CommitBoundary::HardCommitImmediate,
                triggers_downstream: false,
                action: crate::cards::AnytimeActionKind::MoveCropBetweenFields {
                    min_source_crops: 2,
                },
            })],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A034 剪定ばさみ (Loppers): cost 1 wood, 0 printed points, prerequisite
        // 2 occupations (ledger condition column 「職業2」; spec
        // data/bga-card-specs/A034.json — `play.prerequisites` corrected to
        // `occupation_count: 2` after the 2026-11-30 human decision, following
        // the A008 precedent). Effect: after each fence-building action the
        // owner may exchange 1 wood and 1 stock fence for 2 food and 1 point
        // (spec trigger `after_fence_build`, `optional: true`,
        // `frequency: every_use`). The paid "柵" is a fence MATERIAL still in
        // the unbuilt stock, booked on the shared `Player::fences_paid`
        // ledger, so one payment lowers the usable 15-segment budget to 14 —
        // the common fence-payment mechanism E074's card-stored fences are
        // designed against. Built fences can never be demolished (2016
        // Lookout), and the engine's `fences` set must exactly match the
        // pasture borders, so the payment can only ever come from the stock.
        CardDefinition {
            use_limit: None,
            id: "A034".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::AfterFenceBuildExchange {
                    wood_amount: 1,
                    fence_amount: 1,
                    food_amount: 2,
                    points: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A062 樽詰ビール (Beer Keg): cost 1 wood, 0 printed points; in each
        // feeding phase the owner may exchange 1/2/3 grain for 3 food and
        // 0/1/2 bonus points (BGA spec A062, harvest_feeding optional exchange).
        CardDefinition {
            use_limit: None,
            id: "A062".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::HarvestFeedingOptionalExchange {
                options: vec![
                    FeedingExchangeOption {
                        give: vec![(Good::Grain, 1)],
                        take_field_grain: false,
                        receive_food: 3,
                        receive_points: 0,
                        receive_animal: false,
                    },
                    FeedingExchangeOption {
                        give: vec![(Good::Grain, 2)],
                        take_field_grain: false,
                        receive_food: 3,
                        receive_points: 1,
                        receive_animal: false,
                    },
                    FeedingExchangeOption {
                        give: vec![(Good::Grain, 3)],
                        take_field_grain: false,
                        receive_food: 3,
                        receive_points: 2,
                        receive_animal: false,
                    },
                ],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A064 大麦製粉機 (Barley Mill): minor improvement, 1 printed point, no
        // prerequisites. The printed cost line 「1 木,4 レンガ/2 石」
        // (agricola.cloudfree.jp ?p=3361) follows the same comma/slash
        // convention as the verified A055 ("1 木,1 レンガ" -> wood 1 + clay 1)
        // and C044 ("2 木/2 レンガ,1 葦" -> 1 reed plus a choice of 2 wood or
        // 2 clay) transcriptions: 1 wood is always paid and 4 clay OR 2 stone
        // is chosen when playing, so the base wood sits in `cost` and the
        // choice rides OnPlayPayAlternativeCost (the C044 shape). Each
        // harvest's field phase grants 1 food per harvested grain field; the
        // dispatcher runs before crops are removed and each growing grain
        // field yields exactly one grain this field phase, so the shared
        // GrainFieldsGrowing count equals the fields harvested this phase
        // (the A112 equivalence; data/bga-card-specs/A064.json
        // `harvested_grain_field`).
        CardDefinition {
            use_limit: None,
            id: "A064".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 1,
            effects: vec![
                CardEffect::OnPlayPayAlternativeCost {
                    options: vec![vec![(Good::Clay, 4)], vec![(Good::Stone, 2)]],
                },
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::GrainFieldsGrowing,
                    good: Good::Food,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A134 満載畜産家 (Full Farmer): on play gain 1 wood and 1 clay; at the
        // end of the game score 1 point per pasture filled to capacity. Only
        // printed for 3/4 players (spec eligibility "2": "no"), so the
        // trailing MinimumPlayers(3) prerequisite makes this a whole-card
        // requirement that the player-count projection drops at 2 players.
        // Printed points stay 0; the scoring bonus is read from the live final
        // state and never cached into card_points.
        CardDefinition {
            use_limit: None,
            id: "A134".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGain {
                    good: Good::Wood,
                    amount: 1,
                },
                CardEffect::OnPlayGain {
                    good: Good::Clay,
                    amount: 1,
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::FullPastures,
                },
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A002 移動耕作 (Shifting Cultivation): minor improvement, 2 food, no
        // prerequisite, 0 points; on play plow 1 field (adjacency as with the
        // Farmland action) and then pass the card to the left neighbour's hand.
        // agricola.cloudfree.jp ?p=3423: "すぐに畑を1つ耕す。このカードは
        // あなたの前に置かずに、あなたの左隣のプレイヤーの手札に入れる。"
        // The spec's post_play destination is left_neighbor_hand.
        CardDefinition {
            use_limit: None,
            id: "A002".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 2)],
            points: 0,
            effects: vec![CardEffect::OnPlayPlowField {
                fields: 1,
                adjacent: true,
                vegetable_only: false,
            }],
            post_play: crate::cards::PostPlayDestination::LeftNeighborHand,
        },
        // A006 納屋 (Storage Barn): minor improvement, no cost, no
        // prerequisite, 0 points. On play, gain 1 of the good paired with each
        // major improvement already built in front of the owner — Well→stone,
        // Joinery→wood, Pottery→clay, Basketmaker's Workshop→reed (printed
        // text anchor in data/bga-card-base-ledger.csv: 「大きい進歩の井戸、
        // 家具製作所、製陶所、カゴ製作所のいずれかがあれば、すぐに石材、木材、
        // レンガ、葦の対応する1つをそれぞれ得る。このカードはあなたの前に置かず、
        // 左隣のプレイヤーの手札に入れる。」; BGA wiki ?p=3419). Each owned
        // pair grants exactly 1 of its good, unowned pairs and other
        // improvements (fireplaces, ovens) grant nothing; the effect is
        // mandatory (spec `optional: false`). The card does not stay in front
        // of the owner: after play it passes to the left neighbour's hand
        // (spec `post_play.destination = "left_neighbor_hand"`, expressed as
        // `post_play: LeftNeighborHand` — the B002/B008-style mechanism that
        // `dispatch_play` resolves). Spec: data/bga-card-specs/A006.json,
        // test contract: data/bga-card-tests/A006.json.
        CardDefinition {
            use_limit: None,
            id: "A006".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayGainPerMatchingImprovement {
                pairs: vec![
                    (Improvement::Well, Good::Stone),
                    (Improvement::Joinery, Good::Wood),
                    (Improvement::Pottery, Good::Clay),
                    (Improvement::Basketry, Good::Reed),
                ],
            }],
            post_play: crate::cards::PostPlayDestination::LeftNeighborHand,
        },
        // A107 待ち構え (Catcher): no cost, no prerequisites, 0 bonus points.
        // Each time the owner's 1st/2nd/3rd person of the round is placed on a
        // building-material accumulation space that held EXACTLY 5/4/3 goods
        // before the action took them, gain 1 food (BGA wiki A107 p=3318,
        // cross-checked on the English list). The ordinal travels in
        // `DispatchContext::worker_ordinal` and the pre-placement count in
        // `previous_accumulations`, both threaded by the engine's post-work
        // chain; a dispatch path without them grants nothing.
        CardDefinition {
            use_limit: None,
            id: "A107".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerOrdinalAccumulationGain {
                matcher: AccumulationMatcher::BuildingMaterials,
                tiers: vec![
                    (Some(5), vec![(Good::Food, 1)]),
                    (Some(4), vec![(Good::Food, 1)]),
                    (Some(3), vec![(Good::Food, 1)]),
                ],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A103 港の商人 (Portmonger): no cost, 0 points. Each time the owner
        // takes 1/2/3+ food from a food accumulation space (Fishing or Traveling
        // Players), additionally gain 1 vegetable / 1 grain / 1 reed respectively.
        // Tiers are ordered descending so `AtLeast` matches the highest tier only.
        CardDefinition {
            use_limit: None,
            id: "A103".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerAccumulationCountGain {
                matcher: AccumulationMatcher::Food,
                mode: AccumulationCountMode::AtLeast,
                tiers: vec![
                    (3, vec![(Good::Reed, 1)]),
                    (2, vec![(Good::Grain, 1)]),
                    (1, vec![(Good::Vegetable, 1)]),
                ],
                bonus_same_good: 0,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A146 倉庫管理係 (Storehouse Steward): no cost, 0 points. Each time the
        // owner takes EXACTLY 2/3/4/5 food from a food accumulation space, gain
        // 1 stone/reed/clay/wood; 6 or more food grants nothing (BGA wiki A146
        // p=3279 and the English list: "from a food accumulation space"). The
        // pre-placement count equals the amount taken because accumulation
        // spaces pay out everything.
        CardDefinition {
            use_limit: None,
            id: "A146".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerAccumulationCountGain {
                matcher: AccumulationMatcher::Food,
                mode: AccumulationCountMode::Exact,
                tiers: vec![
                    (2, vec![(Good::Stone, 1)]),
                    (3, vec![(Good::Reed, 1)]),
                    (4, vec![(Good::Clay, 1)]),
                    (5, vec![(Good::Wood, 1)]),
                ],
                bonus_same_good: 0,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A149 塗装美術家 (House Artist): a 4-player occupation with no cost,
        // printed prerequisite, or points. After the owner uses Traveling
        // Players, grant a Build Rooms action with one less reed per room.
        CardDefinition {
            use_limit: None,
            id: "A149".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterWorkerSpaceBuildRooms {
                    space: Space::TravelingPlayers,
                    reed_discount_per_room: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A166 草干し (Haydryer): 4-player occupation, no cost, 0 points.
        // Immediately before each harvest (`harvest_start`), the owner may buy
        // 1 cattle for 4 food minus 1 food per pasture (min 0).
        CardDefinition {
            use_limit: None,
            id: "A166".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::HarvestStartBuyAnimalPerPasture {
                    animal: Animal::Cattle,
                    base_food: 4,
                    discount_per_pasture: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A167 種畜買い付け人 (Breeder Buyer): 4-player occupation, no cost, 0 points.
        // Each time the owner builds at least 1 room and at least 1 stable on
        // the same turn (`after_worker_space`), they gain 1 sheep/boar/cattle
        // according to their current house material (Wood/Clay/Stone).
        CardDefinition {
            use_limit: None,
            id: "A167".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterWorkerBuildRoomAndStableGainAnimalByHouse {
                    min_rooms: 1,
                    min_stables: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A165 猪飼い (Pig Breeder): 4-player occupation, no cost, 0 points.
        // Printed text: 「このカードを出したときに、すぐ猪1を得る。ラウンド12の
        // 終わりに、置ける場所があれば猪が繁殖する。」 On play, gain 1 boar
        // through the shared OnPlayGainAnimal vocabulary (auto placement:
        // pastures -> unfenced stables -> pet, overflow discarded). The
        // round-12-end breed is the species-specific extra-breeding foundation
        // in crate::card_special_ops (RoundEndExtraBreedRule::pig_breeder_a165,
        // resolved once per game by the engine's round-end boundary): round 12
        // is a non-harvest round, so the extra breed never collides with a
        // harvest breeding phase, and it needs the normal breeding conditions
        // (>= 2 boars and legal housing room; no room means no breed, never a
        // discard). Spec: data/bga-card-specs/A165.json, contract:
        // data/bga-card-tests/A165.json.
        CardDefinition {
            use_limit: None,
            id: "A165".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::OnPlayGainAnimal {
                    animal: Animal::Boar,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A163 熟練建築家 (Building Expert): no cost, 0 points. Each time the
        // owner uses the 「資材市場」 (Resource Market) action space with their
        // 1st/2nd/3rd/4th/5th person, gain 1 wood/clay/reed/stone/stone (BGA
        // wiki A163 p=3262 and the English list). The base ledger and the wiki
        // agree the space is 資材市場 = `Space::ResourceMarket` (the spec JSON's
        // `traveling_players` id is corrected in this PR: 小劇場, not 資材市場,
        // is the engine's `TravelingPlayers`). The Resource Market pays no
        // accumulation, so the tier carries no pre-count condition.
        CardDefinition {
            use_limit: None,
            id: "A163".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerOrdinalAccumulationGain {
                matcher: AccumulationMatcher::Space(Space::ResourceMarket),
                tiers: vec![
                    (None, vec![(Good::Wood, 1)]),
                    (None, vec![(Good::Clay, 1)]),
                    (None, vec![(Good::Reed, 1)]),
                    (None, vec![(Good::Stone, 1)]),
                    (None, vec![(Good::Stone, 1)]),
                ],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A164 柴刈り (Wood Worker): no cost, 0 points. Each time the owner
        // uses one of the wood accumulation spaces Forest / Copse / Grove,
        // they may exchange 1 of the taken wood for 1 sheep; the exchanged
        // wood stays on that accumulation space (BGA wiki A164 p=3261, the
        // English list and the Unofficial Compendium v4.1 A164 entry; spec
        // `return_to: accumulation_space`, data/bga-card-specs/A164.json).
        // The 2016 Consul Dirigens eligibility rule makes A164 a 4-player
        // card, so the effects are guarded by `MinimumPlayers(4)`, the same
        // pattern A161 uses. One row per space fixes the trigger set, the
        // same shape B017 森林鋤 uses for the same three spaces.
        CardDefinition {
            use_limit: None,
            id: "A164".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterWorkerSpendAnimalExchange {
                    space: Space::Forest,
                    give: Good::Wood,
                    give_amount: 1,
                    animal: Animal::Sheep,
                    animal_amount: 1,
                },
                CardEffect::AfterWorkerSpendAnimalExchange {
                    space: Space::Copse,
                    give: Good::Wood,
                    give_amount: 1,
                    animal: Animal::Sheep,
                    animal_amount: 1,
                },
                CardEffect::AfterWorkerSpendAnimalExchange {
                    space: Space::Grove,
                    give: Good::Wood,
                    give_amount: 1,
                    animal: Animal::Sheep,
                    animal_amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A019 手押し鋤 (Handplow): minor improvement costing 1 wood, 0 points,
        // no prerequisites. On play, place a field tile on the round space
        // five rounds ahead (current round + 5) and take it to plow when that
        // round starts. Source: agricola.cloudfree.jp ?p=3406 (BGA card page
        // referenced by data/bga-card-specs/A019.json): 「現在のラウンドに5を足し、
        // そのラウンドスペースに畑タイルを1枚置く。そのラウンドのはじめにその畑を
        // 自分の農場に置ける。」 The card table of the planning document
        // (wood 1 / rounds=remaining) disagrees with the spec JSON; the spec
        // JSON is the source of truth (recorded human decision, 2026-11-30).
        CardDefinition {
            use_limit: None,
            id: "A019".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::Offsets(vec![5]),
                    action: None,
                    from_supply: false,
                    payloads: vec![crate::model::RoundSpacePayload::FieldTile],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A043 堆肥 (Farmyard Manure): minor improvement, no cost and no
        // printed points. Whenever the owner builds at least one stable during
        // their own turn, place 1 food on each of the next 3 round spaces and
        // collect it at the start of those rounds. Several stables built by
        // one action still constitute one trigger. Card text/spec:
        // data/bga-card-specs/A043.json.
        CardDefinition {
            use_limit: None,
            id: "A043".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::AfterStableBuildPlaceFoodOnRoundSpaces {
                    amount: 1,
                    rounds: 3,
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A044 池の小屋 (Pond Hut): minor improvement costing 1 wood, 1 printed
        // point, prerequisite 「ちょうど職業2」 (exactly 2 occupations). On play,
        // place 1 food on each of the next 3 round spaces and gain it when each
        // of those rounds starts. Source: agricola.cloudfree.jp ?p=3381.
        //
        // "Exactly 2" is a lower AND an upper bound, so it needs both
        // prerequisites: `MaximumOccupations` has the same semantics A054's
        // `occupation_count max=3` uses, and B050 carries the maximum-side
        // prerequisite for a printed 「最大〜」 condition. The spec JSON's empty
        // list was the spec-side gap the printed-text audit (PR #738) reported;
        // the base ledger `prerequisite` column ("ちょうど職業2") is the
        // authoritative transcription.
        CardDefinition {
            use_limit: None,
            id: "A044".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::Prerequisite {
                    rule: CardRequirement::MaximumOccupations(2),
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::Offsets(vec![1, 2, 3]),
                    action: None,
                    from_supply: false,
                    payloads: vec![crate::model::RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    }],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A045 防火用貯水池 (Fire Protection Pond): minor improvement costing
        // 1 food, 0 printed points, requires a wooden house. Once the owner lives in
        // a house that is no longer wooden, place 1 food on each of the next
        // 6 round spaces and gain it when each of those rounds starts. The
        // spec records `frequency: once_per_game`, so the shared
        // AfterRenovationPlaceOnRoundSpaces handler fires at most once per
        // game (a second renovation does not schedule a new batch).
        // Source: agricola.cloudfree.jp ?p=3380 (BGA card page referenced by
        // data/bga-card-specs/A045.json): 「住んでいるのが木の家でなくなり次第、
        // その先6ラウンドのスペースに食料1ずつ置く。各ラウンドのはじめにその食料を得る。」
        // The planning card table (`gain_resource(wood, 1)`) disagrees with the
        // spec JSON; the spec JSON is the source of truth
        // (recorded human decision, 2026-11-30). Rounds past 14 are dropped by
        // the schedule helper; the round-start collection is the shared
        // StartRoundCollectOwnRoundSpace half below.
        CardDefinition {
            use_limit: None,
            id: "A045".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 1)],
            points: 0,
            effects: vec![
                CardEffect::AfterRenovationPlaceOnRoundSpaces {
                    good: Good::Food,
                    amount: 1,
                    rounds: 6,
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
                CardEffect::Prerequisite {
                    rule: CardRequirement::HouseIs(crate::model::House::Wood),
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A111 壁装飾人 (Wall Builder): each time you build at least one room,
        // place 1 food on each of the next 4 round spaces; collect all stacked
        // markers at the start of those rounds.
        CardDefinition {
            use_limit: None,
            id: "A111".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::AfterRoomBuildPlaceOnRoundSpaces {
                    good: Good::Food,
                    amount: 1,
                    rounds: 4,
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A041 キッチンスライサー (Vegetable Slicer): minor improvement costing
        // 1 wood, 0 printed points, no prerequisites. Each time the owner
        // upgrades a かまど (Fireplace2/Fireplace3) into a 調理場
        // (Hearth4/Hearth5), immediately gain 2 wood and 1 vegetable. Not
        // retroactive: a hearth already owned when this card is played does
        // not pay out. Source: agricola.cloudfree.jp ?p=3384 (BGA card page
        // referenced by data/bga-card-specs/A041.json): 「かまどを調理場に
        // 改良するたびに、すぐに木材2と野菜1を得る。（さかのぼって適用しない）」
        // The gain fires from the clay-construction After scan; the handler
        // detects the upgrade by diffing the pre-action player snapshot's
        // improvements against the post-action set.
        CardDefinition {
            use_limit: None,
            id: "A041".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::AfterFireplaceUpgradeGain {
                wood: 2,
                vegetable: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A047 格子垣 (Trellises): minor improvement costing 1 wood, 0 points,
        // no prerequisites. On play, place 1 food on each of the next round
        // spaces up to the number of fences the owner has ALREADY built (the
        // count is read at play time) and gain each one when its round
        // starts. Source: agricola.cloudfree.jp ?p=3378.
        CardDefinition {
            use_limit: None,
            id: "A047".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::PerFenceBuilt,
                    action: None,
                    from_supply: false,
                    payloads: vec![crate::model::RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    }],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A120 レンガ大工 (Clay Hut Builder): occupation, no cost, no
        // prerequisites, 0 points. When a renovation leaves the house no
        // longer wooden, place 2 clay on each of the next 5 round spaces and
        // collect the clay when each of those rounds starts (once per game).
        // Spec: data/bga-card-specs/A120.json (after_renovation with the
        // negated house_is wood condition -> place_on_round_spaces clay 2
        // rounds 5, frequency once_per_game; round_start -> gain clay 2 when
        // the round space carries this card's clay). The placement half is
        // AfterRenovationPlaceOnRoundSpaces; the round-start collection is
        // the shared StartRoundCollectOwnRoundSpace variant. Rounds past 14
        // are dropped by the schedule helper, and a second renovation does
        // not reschedule (once per game). Source page: agricola.cloudfree.jp
        // ?p=3305 (card cost/prereq/points/effect row).
        CardDefinition {
            use_limit: None,
            id: "A120".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::AfterRenovationPlaceOnRoundSpaces {
                    good: Good::Clay,
                    amount: 2,
                    rounds: 5,
                },
                CardEffect::OnPlayScheduleNonWoodHouse {
                    good: Good::Clay,
                    amount: 2,
                    rounds: 5,
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A017 開墾鋤 (Reclamation Plow): minor improvement, cost 1 wood, 0 VP, no prerequisite.
        // After the next time you take animals from an accumulation space and accommodate
        // all of them on your farm, you can plow 1 field.
        CardDefinition {
            use_limit: None,
            id: "A017".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::PlowField {
                trigger: crate::cards::PlowFieldTrigger::AfterAccumulatedAnimalsAccommodated,
                amount: 1,
                optional: true,
                once_per_game: true,
                cost: None,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A030 パン焼き天板 (Baking Sheet): cost 0, requires no grain fields
        // (`grain_field_count = 0`), 0 printed points. After each Bake Bread
        // action, the owner may optionally exchange 1 grain for 2 food and 1
        // bonus point (data/bga-card-specs/A030.json).
        CardDefinition {
            use_limit: None,
            id: "A030".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::ExactCropFields {
                        crop: crate::model::Crop::Grain,
                        number: 0,
                    },
                },
                CardEffect::AfterBakeBreadOptionalExchange {
                    give: Good::Grain,
                    give_amount: 1,
                    receive: Good::Food,
                    receive_amount: 2,
                    bonus_points: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A054 Credit: the recurring debt is not a cost of playing the card.
        CardDefinition {
            use_limit: None,
            id: "A054".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MaximumOccupations(3),
                },
                CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 5,
                },
                CardEffect::NonHarvestRoundEndFoodDebt,
            ],
            post_play: super::PostPlayDestination::PlayedArea,
        },
        // A055 物置 (Junk Room): cost 1 wood + 1 clay, 0 points.
        // Each time you play or build a major or minor improvement (including
        // A055 itself), gain 1 food. Kept out of verified_basic_card_set (#91).
        CardDefinition {
            use_limit: None,
            id: "A055".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1), (Good::Clay, 1)],
            points: 0,
            effects: vec![CardEffect::AfterImprovementGain {
                good: Good::Food,
                amount: 1,
                include_self: true,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A033 新しい土地 (Big Country): minor improvement, no cost, 0 printed
        // points, prerequisite: all 15 farmyard spaces used (no empty cell
        // without a stable). On play, immediately gain 2 food and 1 bonus point
        // for each complete round not yet started (`14 - round`). Eligible for
        // 2/3/4 players. Spec: data/bga-card-specs/A033.json,
        // tests: data/bga-card-tests/A033.json, wiki: agricola.cloudfree.jp/?p=3392.
        CardDefinition {
            use_limit: None,
            id: "A033".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::FarmyardAllUsed,
                },
                CardEffect::OnPlayGainPerRemainingRound {
                    good: Good::Food,
                    amount: 2,
                    bonus_points: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A028 森の学校 (Forest School): minor improvement, cost 1 wood + 1 clay,
        // 1 point. Ignore occupation on Lessons; may pay 1 wood instead of 1 food
        // for occupation costs. Spec: data/bga-card-specs/A028.json.
        CardDefinition {
            use_limit: None,
            id: "A028".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1), (Good::Clay, 1)],
            points: 1,
            effects: vec![
                CardEffect::Passive {
                    rule: PassiveRule::IgnoreOccupationLessons,
                },
                CardEffect::Passive {
                    rule: PassiveRule::SubstituteCost {
                        scope: CostSubstitutionScope::OccupationCost,
                        material_from: Good::Food,
                        material_to: Good::Wood,
                        max_per_action: None,
                    },
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A004 幅木 (Baseboards): alt cost 2 food or 1 grain; gain 1 wood per room + 1 extra if rooms > family; pass left.
        CardDefinition {
            use_limit: None,
            id: "A004".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayPayAlternativeCost {
                    options: vec![vec![(Good::Food, 2)], vec![(Good::Grain, 1)]],
                },
                CardEffect::OnPlayGainWoodPerRoomPlusExtraIfRoomsExceedPeople,
                CardEffect::PostPlayPassLeft,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A009 子供の動物市場 (Young Animal Market): pay 1 sheep, gain 1 cattle; pass left.
        CardDefinition {
            use_limit: None,
            id: "A009".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumAnimals {
                        animal: Animal::Sheep,
                        number: 1,
                    },
                },
                CardEffect::OnPlayExchangeAnimal {
                    give: Animal::Sheep,
                    give_amount: 1,
                    receive: Animal::Cattle,
                    receive_amount: 1,
                },
                CardEffect::PostPlayPassLeft,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "A168".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerOptionalBuyAnimalFromTable {
                space: Space::Lessons,
                sheep_food: 0,
                boar_food: 1,
                cattle_food: 2,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "A147".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterAnimalMarketOptionalBuySameAnimal { food_cost: 1 }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "A093".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterBuildRoomOptionalFamilyGrowth {
                wood_cost: 1,
                grain_cost: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A083 羊飼いの杖 (Shepherd's Crook): minor improvement, cost 1 wood, 0 VP.
        CardDefinition {
            use_limit: None,
            id: "A083".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::AfterFencePlaceSheepOnLargePasture {
                min_spaces: 4,
                amount: 2,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A084 穀物飼料 (Silage): minor improvement, cost 0, prerequisite 2 fields,
        // 0 points. At the end of each round WITHOUT a harvest, the owner may
        // pay 1 grain (from the supply OR from grain standing in the fields)
        // to breed exactly one eligible species (1 offspring). This is not a
        // breeding phase. The engine resolves the printed "may" greedily: it
        // fires whenever the owner can pay and has at least one breedable species
        // (>=2 animals and room for one more); species are picked in the fixed
        // order sheep -> boar -> cattle. Spec: data/bga-card-specs/A084.json.
        CardDefinition {
            use_limit: None,
            id: "A084".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumFields(2),
                },
                CardEffect::SpecialBreed {
                    grain: 1,
                    allow_field_grain: true,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A046 蹄ナイフ (Claw Knife): minor improvement, cost 1 wood, prereq
        // exactly 1 pasture, 0 points. Each time you use Sheep Market, place 1
        // food on each of the next 2 round spaces and collect it at the start
        // of those rounds. Source: agricola.cloudfree.jp ?p=3379.
        CardDefinition {
            use_limit: None,
            id: "A046".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::ExactPastureCount(1),
                },
                CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
                    spaces: vec![Space::SheepMarket],
                    targets: crate::cards::RoundSpaceTargets::Offsets(vec![1, 2]),
                    payloads: vec![crate::model::RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    }],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A138 もり打ち (Harpooner): after using Fishing, may pay 1 wood to
        // gain 1 food per person and 1 reed.
        CardDefinition {
            use_limit: None,
            id: "A138".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::AfterWorkerOptionalPayForFoodPerPersonAndGood {
                    space: Space::Fishing,
                    give: Good::Wood,
                    give_amount: 1,
                    food_per_person: 1,
                    bonus_good: Good::Reed,
                    bonus_amount: 1,
                },
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "A128".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OtherPlayerInterruptCard {
                kind: crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind::A128ShoreArchitect,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "A132".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OtherPlayerInterruptCard {
                kind: crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind::A132TavernKeeper,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "A142".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OtherPlayerInterruptCard {
                kind: crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind::A142CordMaker,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "A150".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OtherPlayerInterruptCard {
                kind: crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind::A150Stagehand,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "A154".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OtherPlayerInterruptCard {
                kind: crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind::A154Quartermaster,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "A156".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OtherPlayerInterruptCard {
                kind: crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind::A156Buyer,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "A158".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OtherPlayerInterruptCard {
                kind: crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind::A158KitchenArtist,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "A160".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OtherPlayerInterruptCard {
                kind: crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind::A160LutePlayer,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A123 梁打ち (Frame Builder): occupation, no cost, no prerequisites, 0 points.
        // Each time you build a room (once per room) or renovate (once per action),
        // you may replace exactly 2 clay or 2 stone with 1 wood.
        // Spec: data/bga-card-specs/A123.json.
        CardDefinition {
            use_limit: None,
            id: "A123".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::Passive {
                rule: PassiveRule::FrameBuilderRoomAndRenovationSubstitution,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A126 熟練職人 (Master Workman): occupation, no cost, 0 points. Before
        // each use of the round card revealed in round 1/2/3/4, gain 1 wood/
        // clay/reed/stone respectively (agricola.cloudfree.jp ?p=3299; ledger
        // card_text: ラウンド1/2/3/4のアクションスペースカードを使うたびに、
        // その前に木材/レンガ/葦/石材を1つ得る). The 2016 stage structure
        // reveals exactly one stage-1 card per round in rounds 1-4
        // (MajorImprovement/Fencing/GrainUtilization/SheepMarket shuffled), so
        // the printed "round N action space card" is the card sitting in the
        // Nth reveal slot, and the resource depends on that slot. The gain
        // lands BEFORE the action executes (spec `before_worker_space`), so it
        // may pay for the action itself; the engine commits it through the
        // shared pre-placement income point (`grant_placement_income`) that
        // C158 uses, keyed off the existing
        // `BeforeWorkerGainIfRevealedInRounds` rows. Every use pays again
        // (spec `frequency: every_use`, `optional: false`).
        // Spec: data/bga-card-specs/A126.json, test contract:
        // data/bga-card-tests/A126.json.
        CardDefinition {
            use_limit: None,
            id: "A126".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::BeforeWorkerGainIfRevealedInRounds {
                    rounds: vec![1],
                    good: Good::Wood,
                    amount: 1,
                },
                CardEffect::BeforeWorkerGainIfRevealedInRounds {
                    rounds: vec![2],
                    good: Good::Clay,
                    amount: 1,
                },
                CardEffect::BeforeWorkerGainIfRevealedInRounds {
                    rounds: vec![3],
                    good: Good::Reed,
                    amount: 1,
                },
                CardEffect::BeforeWorkerGainIfRevealedInRounds {
                    rounds: vec![4],
                    good: Good::Stone,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A027 窯置き場 (Oven Site): free minor improvement, 0 printed points,
        // requires 「かまどと調理場両方」 (Fireplace AND Cooking Hearth). On play,
        // gain 2 wood, then immediately build a Clay Oven or a Stone Oven out
        // of the improvement market at the fixed substitute cost of 1 clay + 1
        // stone for either oven (ledger card_text: 「このときの建設コストはどちらを
        // 建設してもレンガ1と石材1だけ」; spec play: [on_play], effect orders 0
        // then 1). The granted build resolves in the play's Before chain via
        // `CardEffect::OnPlayBuildMajorImprovement` with the deterministic
        // first-payable-option policy (data/bga-card-specs/A027.json).
        CardDefinition {
            use_limit: None,
            id: "A027".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::HasFireplaceAndCookingHearth,
                },
                CardEffect::OnPlayGain {
                    good: Good::Wood,
                    amount: 2,
                },
                CardEffect::OnPlayBuildMajorImprovement {
                    options: vec![Improvement::ClayOven, Improvement::StoneOven],
                    cost: vec![(Good::Clay, 1), (Good::Stone, 1)],
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A141 Turnip Farmer: both listed spaces must be occupied when
        // the workers are about to return home. No requirement that the
        // owner used either space.
        CardDefinition {
            use_limit: None,
            id: "A141".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::ReturningHomeGainIf {
                    condition: crate::returning_home::ReturningHomeGainCondition::BothSpacesOccupied {
                        first: Space::DayLaborer,
                        second: Space::GrainSeeds,
                    },
                    good: Good::Vegetable,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
    ]
}

#[cfg(test)]
mod a093_headless_regression {
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Space};
    use crate::pending::{PendingResolution, Transition};

    #[test]
    fn farming_expansion_finishes_when_headless_player_declines_a093() {
        let mut interactive =
            Game::with_cards(Config::default(), crate::cards::card_set_for_game(2, true)).unwrap();
        let seat = interactive.public.active_player;
        let owner = &mut interactive.public.players[seat];
        owner.played_cards.push("A093".into());
        owner.supply.wood = 6;
        owner.supply.reed = 2;
        owner.supply.grain = 1;
        let cell = interactive.detail_hints(Space::FarmExpansion).room_cells[0];
        let action = Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![cell],
                stables: vec![],
            },
        };
        let mut automatic = interactive.clone();
        let Transition::Paused(pending) = interactive.apply_with_decisions(action.clone()).unwrap()
        else {
            panic!("an interactive player must still get A093's offer")
        };
        assert_eq!(pending.player, seat);
        interactive
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed":false}),
            })
            .unwrap();
        automatic.apply(action).unwrap();
        assert!(!automatic.has_pending());
        assert_eq!(automatic.public.players[seat].family, 2);
        assert_eq!(automatic.public.players[seat].supply.grain, 1);
        assert_eq!(automatic.public.players[seat].rooms(), 3);
        assert_eq!(automatic.state_hash(), interactive.state_hash());
    }
}

#[cfg(test)]
mod verified_band_a_tests {
    use super::super::*;
    use crate::model::{Improvement, Pasture};

    #[test]
    fn a031_counts_major_improvements_up_to_unused_spaces() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let card = set.definitions.iter().find(|c| c.id == "A031").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Food, 2)]);
        let mut p = Player::new(0, 0);
        p.played_cards.push("A031".into());
        assert_eq!(end_game_bonus(&set, &p), 0);
        p.improvements = vec![Improvement::Fireplace2, Improvement::ClayOven];
        assert_eq!(end_game_bonus(&set, &p), 2);
        for cell in &mut p.farm[2..] {
            cell.tile = Tile::Room;
        }
        p.farm[0].tile = Tile::Empty;
        p.farm[1].tile = Tile::Empty;
        p.farm[1].stable = true;
        assert_eq!(end_game_bonus(&set, &p), 1);
        p.farm[0].stable = true;
        assert_eq!(end_game_bonus(&set, &p), 0);
    }

    #[test]
    fn a099_two_points_per_large_pasture() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("A099".into());
        assert_eq!(end_game_bonus(&set, &p), 0);
        // 2マス牧場は対象外。
        p.pastures.push(Pasture {
            id: 1,
            cells: vec![1, 2],
            animal: None,
            quantity: 0,
        });
        assert_eq!(end_game_bonus(&set, &p), 0);
        // 3マス以上の牧場1つにつき2点。
        p.pastures[0].cells.push(3);
        assert_eq!(end_game_bonus(&set, &p), 2);
        p.pastures.push(Pasture {
            id: 2,
            cells: vec![10, 11, 12, 13],
            animal: None,
            quantity: 0,
        });
        assert_eq!(end_game_bonus(&set, &p), 4);
    }

    #[test]
    fn a101_one_point_per_cooking_improvement() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("A101".into());
        assert_eq!(end_game_bonus(&set, &p), 0);
        // かまど系は対象、窯やその他は対象外。
        p.improvements.push(Improvement::Fireplace2);
        p.improvements.push(Improvement::Hearth4);
        p.improvements.push(Improvement::ClayOven);
        p.improvements.push(Improvement::Well);
        assert_eq!(end_game_bonus(&set, &p), 2);
    }

    #[test]
    fn a106_food_per_last_crop_harvested() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("A106".into());
        // 最後の1つを収穫する畑がない場合は得ない。
        p.farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 0);
        // 最後の小麦1畑→2、最後の野菜1畑→1。
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        p.farm[3].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 3);
        // 残り1の小麦/野菜が無くなれば発動しない。
        p.farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        p.farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 5);
    }

    #[test]
    fn a117_wood_per_improvement_in_front() {
        let mut set = CardSet {
            definitions: verified_band_a_cards(),
        };
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "minor1".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        let mut p = Player::new(0, 0);
        p.supply.wood = 5;
        assert_eq!(improvement_count_in_front(&set, &p), 0);
        p.played_cards.push("minor1".into());
        p.improvements.push(Improvement::Well);
        assert_eq!(improvement_count_in_front(&set, &p), 2);
        play(
            &set,
            &mut vec!["A117".into()],
            &mut p,
            "A117",
            CardKind::Occupation,
            1,
            0,
        )
        .unwrap();
        // 進歩2つにつき木2。
        assert_eq!(p.supply.wood, 7);
        // A117自体（職業）はカウントされない。
        p.played_cards.push("A117".into());
        assert_eq!(improvement_count_in_front(&set, &p), 2);
    }

    fn a091_test_game() -> crate::model::Game {
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).expect("verified 2-player set");
        let a091 = verified_band_a_cards()
            .into_iter()
            .find(|c| c.id == "A091")
            .expect("A091 must be registered in band A");
        set.definitions.push(a091);

        let mut hand0: Vec<String> = vec!["A091".to_owned()];
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand0.len() < 7 && card.id != "A091" {
                hand0.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement && hand0.len() < 14 {
                hand0.push(card.id.clone());
            }
        }
        let mut hand1: Vec<String> = Vec::new();
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand1.len() < 7 && !hand0.contains(&card.id) {
                hand1.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement
                && hand1.len() < 14
                && !hand0.contains(&card.id)
            {
                hand1.push(card.id.clone());
            }
        }

        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            set,
            vec![hand0, hand1],
            0,
        )
        .expect("A091 test game setup")
    }

    #[test]
    fn a091_definition_is_paid_extra_plow_on_wood_spaces() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let card = set.definition("A091").expect("A091");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::PlowField {
                trigger: crate::cards::PlowFieldTrigger::AfterWorkerSpaces { spaces },
                amount: 1,
                optional: true,
                once_per_game: false,
                cost: Some((Good::Food, 3)),
            } if spaces == &vec![Space::Forest, Space::Copse, Space::Grove]
        )));
    }

    #[test]
    fn a091_plows_extra_on_forest_for_3_food_and_not_without_food() {
        use crate::engine::{Action, Detail};
        use crate::pending::{PendingKind, PendingResolution, Transition};

        // With 3 food in stock, using Forest offers the paid extra plow;
        // accepting pays the food and plows the chosen field.
        let mut game = a091_test_game();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "A091".into(),
            },
        })
        .expect("play A091");
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .expect("opponent takes Clay Pit");
        game.public.players[0].supply.food = 3;
        let tr = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("forest with 3 food");
        match &tr {
            Transition::Paused(p) => match &p.kind {
                PendingKind::PlowFields {
                    source_card,
                    amount,
                    cost,
                    ..
                } => {
                    assert_eq!(source_card, "A091");
                    assert_eq!(*amount, 1);
                    assert_eq!(*cost, Some((Good::Food, 3)));
                }
                other => panic!("expected PlowFields pending, got {other:?}"),
            },
            other => panic!("expected Paused for A091 extra plow, got {other:?}"),
        }
        game.resolve_pending_and_resume(PendingResolution::PlowFields {
            site_indices: vec![0],
        })
        .expect("resolve A091 extra plow");
        let p0 = &game.public.players[0];
        assert_eq!(p0.supply.food, 0, "3 food paid for the extra field");
        assert_eq!(
            p0.farm
                .iter()
                .filter(|c| matches!(c.tile, Tile::Field { .. }))
                .count(),
            1
        );

        // With only 2 food, Forest completes with no extra-plow offer and
        // the food stays unspent.
        let mut game = a091_test_game();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "A091".into(),
            },
        })
        .expect("play A091");
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .expect("opponent takes Clay Pit");
        game.public.players[0].supply.food = 2;
        let tr = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("forest with 2 food");
        assert!(
            matches!(tr, Transition::Completed),
            "no A091 extra plow without 3 food, got {tr:?}"
        );
        let p0 = &game.public.players[0];
        assert_eq!(p0.supply.food, 2);
        assert_eq!(
            p0.farm
                .iter()
                .filter(|c| matches!(c.tile, Tile::Field { .. }))
                .count(),
            0
        );
    }

    #[test]
    fn band_a_cards_are_absent_from_the_two_player_preset() {
        let preset = verified_basic_card_set(2).unwrap();
        for id in [
            "A099", "A101", "A106", "A117", "A140", "A155", "A065", "A002", "A006", "A069",
        ] {
            assert!(
                preset.definition(id).is_none(),
                "{id} must stay out of the A/B two-player preset"
            );
        }
    }

    #[test]
    fn a155_gains_wood_and_grain_on_traveling_players() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("A155".into());
        after_worker(&set, &mut p, Space::TravelingPlayers).unwrap();
        assert_eq!(p.supply.wood, 1);
        assert_eq!(p.supply.grain, 1);
        assert_eq!(p.supply.food, 0);
        // Multiple uses accumulate.
        after_worker(&set, &mut p, Space::TravelingPlayers).unwrap();
        assert_eq!(p.supply.wood, 2);
        assert_eq!(p.supply.grain, 2);
    }

    #[test]
    fn a155_not_triggered_by_other_spaces() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("A155".into());
        after_worker(&set, &mut p, Space::Forest).unwrap();
        after_worker(&set, &mut p, Space::ClayPit).unwrap();
        after_worker(&set, &mut p, Space::DayLaborer).unwrap();
        assert_eq!(p.supply.wood, 0);
        assert_eq!(p.supply.grain, 0);
    }

    #[test]
    fn a155_requires_four_players() {
        // Card has MinimumPlayers(4) prerequisite.
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let card = set.definition("A155").unwrap();
        let has_min_players = card.effects.iter().any(|e| {
            matches!(
                e,
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4)
                }
            )
        });
        assert!(
            has_min_players,
            "A155 should have MinimumPlayers(4) prerequisite"
        );
        let p = Player::new(0, 0);
        assert!(
            can_play(&set, card, &p, 1, 0),
            "A155 should be playable via can_play"
        );
    }

    #[test]
    fn a008_grain_vegetable_fixed_with_prereqs() {
        let mut set = CardSet {
            definitions: verified_band_a_cards(),
        };
        // Add a dummy minor improvement for counting
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "minor1".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        // Test 1: prerequisite fails with 0 occupations
        let mut p = Player::new(0, 5); // 5 food for reed cost
        p.supply.reed = 1;
        p.improvements.push(Improvement::Well); // 1 base improvement
        let result = play(
            &set,
            &mut vec!["A008".into()],
            &mut p,
            "A008",
            CardKind::MinorImprovement,
            1, // reed cost
            1,
        );
        assert!(result.is_err(), "Should fail with 0 occupations");

        // Test 2: prerequisite fails with 1 occupation
        p = Player::new(0, 5);
        p.supply.reed = 1;
        p.improvements.push(Improvement::Well);
        p.played_cards.push("A117".into()); // 1 occupation
        let result = play(
            &set,
            &mut vec!["A008".into()],
            &mut p,
            "A008",
            CardKind::MinorImprovement,
            1,
            1,
        );
        assert!(result.is_err(), "Should fail with 1 occupation");

        // Test 3: prerequisite fails with 2 occupations but <2 improvements
        p = Player::new(0, 5);
        p.supply.reed = 1;
        p.improvements.push(Improvement::Well); // only 1 improvement (base)
        p.played_cards.push("A117".into());
        p.played_cards.push("A101".into()); // 2 occupations
        assert_eq!(improvement_count_in_front(&set, &p), 1); // base only
        let result = play(
            &set,
            &mut vec!["A008".into()],
            &mut p,
            "A008",
            CardKind::MinorImprovement,
            1,
            1,
        );
        assert!(
            result.is_err(),
            "Should fail with 2 occupations but <2 improvements"
        );

        // Test 4: prerequisite passes with 2 occupations and 2 improvements (base + 1 minor)
        p = Player::new(0, 5);
        p.supply.reed = 1;
        p.improvements.push(Improvement::Well);
        p.improvements.push(Improvement::Fireplace2); // 2 improvements (base + 1 minor)
        p.played_cards.push("A117".into());
        p.played_cards.push("A101".into()); // 2 occupations
        assert_eq!(improvement_count_in_front(&set, &p), 2);
        play(
            &set,
            &mut vec!["A008".into()],
            &mut p,
            "A008",
            CardKind::MinorImprovement,
            1,
            1,
        )
        .unwrap();
        // Fixed 1 grain + 1 vegetable regardless of improvement count
        assert_eq!(p.supply.grain, 1);
        assert_eq!(p.supply.vegetable, 1);

        // Test 5: with more improvements, still fixed 1 grain + 1 vegetable
        p = Player::new(0, 5);
        p.supply.reed = 1;
        p.improvements.push(Improvement::Well);
        p.improvements.push(Improvement::Fireplace2);
        p.improvements.push(Improvement::Hearth4); // 3 improvements (base + 2 minors)
        p.played_cards.push("A117".into());
        p.played_cards.push("A101".into());
        assert_eq!(improvement_count_in_front(&set, &p), 3);
        play(
            &set,
            &mut vec!["A008".into()],
            &mut p,
            "A008",
            CardKind::MinorImprovement,
            1,
            1,
        )
        .unwrap();
        // Still fixed 1 grain + 1 vegetable
        assert_eq!(p.supply.grain, 1);
        assert_eq!(p.supply.vegetable, 1);
    }

    /// Printed cost (spec `play.cost` = reed 1, ledger `reed:1`): with both
    /// prerequisites met but no reed in supply the play must be rejected
    /// before any on-play gain resolves (PR #411 audit: 葦不足拒否の明示ケース
    /// が無い)。
    #[test]
    fn a008_reed_cost_required() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut p = Player::new(0, 5);
        p.supply.reed = 0;
        p.improvements.push(Improvement::Well);
        p.improvements.push(Improvement::Fireplace2);
        p.played_cards.push("A117".into());
        p.played_cards.push("A101".into());
        let mut hand = vec!["A008".to_owned()];
        let result = play(
            &set,
            &mut hand,
            &mut p,
            "A008",
            CardKind::MinorImprovement,
            1,
            1,
        );
        assert!(
            result.is_err(),
            "A008 must be rejected while the 1 reed cost is unaffordable"
        );
        assert_eq!(p.supply.grain, 0, "no grain on a rejected play");
        assert_eq!(p.supply.vegetable, 0, "no vegetable on a rejected play");
        assert!(
            !p.played_cards.iter().any(|id| id == "A008"),
            "the card never reaches the played area"
        );
        assert_eq!(hand, vec!["A008".to_owned()], "the card stays in hand");
    }

    /// Printed text (ledger `card_text`): 「このカードはあなたの前に置かず、
    /// 左隣のプレイヤーの手札に入れる」= spec `post_play.destination =
    /// left_neighbor_hand`. After the play the card must leave the owner's
    /// played area through the shared post-play path (Issue #365,
    /// `card_zones::handle_post_play_destination`, the helper `dispatch_play`
    /// runs after every play) and arrive in the left neighbour's hand
    /// (PR #411 audit: post_play の検証が無い)。
    #[test]
    fn a008_passes_to_left_neighbor_hand_after_play() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let card = set.definition("A008").expect("A008 is in the band A pool");
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::LeftNeighborHand,
            "definition carries the printed pass-left destination"
        );

        // Whole-deck partition: every definition except the played A008 starts
        // in the undealt zone so `validate_card_partition` can hold after the
        // transfer (it requires each of the 75 band A cards in exactly one zone).
        let undealt: Vec<String> = set
            .definitions
            .iter()
            .map(|definition| definition.id.clone())
            .filter(|id| id != "A008")
            .collect();
        let mut cards = CardState {
            hands: vec![vec![], vec![]],
            undealt,
            discarded: Default::default(),
        };
        let mut players = vec![Player::new(0, 5), Player::new(1, 5)];
        let mut market = vec![];
        // Post-play state: the just-played card sits in the owner's played area.
        players[0].played_cards.push("A008".to_owned());
        let mut ctx = crate::card_zones::CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
        };
        crate::card_zones::handle_post_play_destination(&mut ctx, &set, 0, "A008", 2)
            .expect("A008 must pass to the left neighbour");
        assert!(
            ctx.players[0].played_cards.is_empty(),
            "the card must not stay in front of the owner"
        );
        assert_eq!(
            ctx.cards.hands[1],
            vec!["A008".to_owned()],
            "the left neighbour holds the card"
        );
        assert!(
            ctx.cards.hands[0].is_empty(),
            "the owner's hand does not receive the card back"
        );
        crate::card_zones::validate_card_partition(&set, ctx.cards, ctx.players)
            .expect("card zones stay partitioned");
    }

    /// The definition must mirror the printed body recorded in
    /// `data/bga-card-specs/A008.json` (cost 1 reed, prerequisites 2
    /// occupations + 2 improvements, on-play grain 1 + vegetable 1, pass left,
    /// 0 points). The spec JSON plus the ledger card text are the source of
    /// truth for this comparison (PR #411:印刷本文どおりに発動条件・対象範囲・
    /// コストを固定する)。
    #[test]
    fn a008_spec_json_matches_printed_body() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let path = root.join("data").join("bga-card-specs").join("A008.json");
        let text = std::fs::read_to_string(&path).expect("read data/bga-card-specs/A008.json");
        let spec: serde_json::Value = serde_json::from_str(&text).expect("A008 spec is valid JSON");
        assert_eq!(spec["card_id"], "A008");
        assert_eq!(spec["play"]["cost"][0]["good"], "reed");
        assert_eq!(spec["play"]["cost"][0]["amount"], 1);
        let prereqs = spec["play"]["prerequisites"]
            .as_array()
            .expect("spec carries prerequisites");
        assert_eq!(prereqs.len(), 2, "printed prerequisite count");
        assert_eq!(prereqs[0]["predicate"], "occupation_count");
        assert_eq!(prereqs[0]["params"]["n"], 2);
        assert_eq!(prereqs[1]["predicate"], "improvement_count");
        assert_eq!(prereqs[1]["params"]["n"], 2);
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["effects"][0]["trigger"], "on_play");
        let steps = spec["effects"][0]["steps"]
            .as_array()
            .expect("on-play steps");
        assert_eq!(steps.len(), 2, "grain then vegetable");
        assert_eq!(steps[0]["operation"], "gain_resource");
        assert_eq!(steps[0]["params"]["good"], "grain");
        assert_eq!(steps[0]["params"]["amount"], 1);
        assert_eq!(steps[1]["params"]["good"], "vegetable");
        assert_eq!(steps[1]["params"]["amount"], 1);
        assert_eq!(spec["post_play"]["destination"], "left_neighbor_hand");

        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let card = set.definition("A008").expect("A008 is in the band A pool");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Reed, 1)]);
        assert_eq!(card.points, 0);
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::LeftNeighborHand
        );
        let gains: Vec<(Good, u32)> = card
            .effects
            .iter()
            .filter_map(|effect| match effect {
                CardEffect::OnPlayGain { good, amount } => Some((*good, *amount)),
                _ => None,
            })
            .collect();
        assert_eq!(
            gains,
            vec![(Good::Grain, 1), (Good::Vegetable, 1)],
            "on-play gains mirror the printed steps"
        );
        assert!(
            card.effects.iter().any(|effect| matches!(
                effect,
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2)
                }
            )),
            "printed prerequisite: at least 2 occupations"
        );
        assert!(
            card.effects.iter().any(|effect| matches!(
                effect,
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumImprovements(2)
                }
            )),
            "printed prerequisite: at least 2 improvements"
        );
    }
    #[test]
    fn a065_requires_three_fields_to_play() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let card = set.definition("A065").expect("A065 is registered");
        assert!(card.cost.is_empty(), "A065 has no play cost");
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumFields(3)
            }
        )));

        let mut player = Player::new(0, 0);
        for cell in &mut player.farm[..2] {
            cell.tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        assert!(
            !crate::cards::can_play(&set, card, &player, 1, 0),
            "two fields are below the printed three-field prerequisite"
        );
        player.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        assert!(
            crate::cards::can_play(&set, card, &player, 1, 0),
            "exactly three fields meets the prerequisite"
        );
    }

    /// A079 園芸用くわ (Garden Hoe): dispatch one Sow through the shared
    /// after-sow dispatcher with a rich payload and return the owner.
    fn a079_after_sow(unconditional: bool, plantings: &[(usize, crate::model::Crop)]) -> Player {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
        players[0].played_cards.push("A079".into());
        let plants: Vec<crate::engine::Plant> = plantings
            .iter()
            .map(|&(cell, crop)| crate::engine::Plant {
                cell,
                crop,
                extra: false,
            })
            .collect();
        let payload = crate::sow_hooks::SowPayload::from_plantings(
            &players[0],
            Some(Space::GrainUtilization),
            unconditional,
            &plants,
            &[],
        );
        let mut cards = crate::cards::CardState::default();
        let mut accumulations = std::collections::BTreeMap::new();
        let mut market = vec![];
        let mut well = std::collections::BTreeMap::new();
        let mut budget = 64u32;
        let mut uses = std::collections::BTreeMap::new();
        let mut uses_game = std::collections::BTreeMap::new();
        let limits = std::collections::BTreeMap::new();
        let mut pending = None;
        crate::card_events::dispatch_after_sow_with_payload(
            &set,
            0,
            Some(&payload),
            &mut cards,
            &mut players,
            &mut accumulations,
            &mut market,
            &mut well,
            5,
            &std::collections::BTreeSet::new(),
            &mut budget,
            &mut uses,
            &mut uses_game,
            &limits,
            &mut pending,
        )
        .unwrap();
        assert!(pending.is_none(), "unconditional gains never pause");
        players.into_iter().next().unwrap()
    }

    /// A079-normal: an unconditional Sow planting a vegetable in at least
    /// one field grants 1 clay + 1 stone, once per Sow action even when
    /// two vegetable fields are sown (spec `A079-normal`/`A079-boundary`).
    #[test]
    fn a079_gains_clay_and_stone_per_unconditional_vegetable_sow() {
        let p = a079_after_sow(
            true,
            &[
                (1, crate::model::Crop::Vegetable),
                (2, crate::model::Crop::Vegetable),
                (3, crate::model::Crop::Grain),
            ],
        );
        assert_eq!(p.supply.clay, 1, "once per action, not per vegetable field");
        assert_eq!(p.supply.stone, 1);
        let card = CardSet {
            definitions: verified_band_a_cards(),
        }
        .definition("A079")
        .unwrap()
        .clone();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
    }

    /// A079-not-triggered: grain-only unconditional sows, restricted
    /// (card-granted) vegetable sows, and other players' sows grant
    /// nothing (spec `A079-not-triggered`).
    #[test]
    fn a079_not_triggered_by_grain_only_or_restricted_sow() {
        let grain_only = a079_after_sow(true, &[(1, crate::model::Crop::Grain)]);
        assert_eq!(grain_only.supply.clay, 0);
        assert_eq!(grain_only.supply.stone, 0);
        let restricted = a079_after_sow(false, &[(1, crate::model::Crop::Vegetable)]);
        assert_eq!(restricted.supply.clay, 0);
        assert_eq!(restricted.supply.stone, 0);
    }

    #[test]
    fn a002_plows_one_field_adjacent_required() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut hand = vec!["A002".into()];
        let mut p = Player::new(0, 2); // 2 food for cost
                                       // No fields yet, should plow first field (cell 1)
        play(
            &set,
            &mut hand,
            &mut p,
            "A002",
            CardKind::MinorImprovement,
            0,
            0,
        )
        .unwrap();
        assert_eq!(p.fields(), 1, "A002 should plow 1 field");
        // Field should be adjacent to existing (first field is always valid)
        assert!(matches!(
            p.farm[1].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        ));
        // Cost paid
        assert_eq!(p.supply.food, 0);
        // Card moved to played
        assert_eq!(p.played_cards, vec!["A002"]);
    }

    #[test]
    fn a002_play_is_rejected_without_two_food() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut hand = vec!["A002".into()];
        let mut p = Player::new(0, 1);

        assert!(play(
            &set,
            &mut hand,
            &mut p,
            "A002",
            CardKind::MinorImprovement,
            0,
            0,
        )
        .is_err());
        assert_eq!(p.supply.food, 1, "failed play must not charge food");
        assert_eq!(p.fields(), 0, "unplayed A002 must not plow a field");
        assert!(p.played_cards.is_empty());
        assert_eq!(hand, vec!["A002"]);
    }

    #[test]
    fn a002_adjacent_enforced_no_isolated_field() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut hand = vec!["A002".into()];
        let mut p = Player::new(0, 2);
        // Pre-place a field at cell 5 (isolated)
        p.farm[5].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        // Play A002 - should plow adjacent to cell 5 (cell 4 or 6)
        play(
            &set,
            &mut hand,
            &mut p,
            "A002",
            CardKind::MinorImprovement,
            0,
            0,
        )
        .unwrap();
        assert_eq!(p.fields(), 2);
        // New field must be adjacent to cell 5
        let new_field_pos = p
            .farm
            .iter()
            .enumerate()
            .find(|(i, c)| {
                *i != 5
                    && matches!(
                        c.tile,
                        Tile::Field {
                            crop: None,
                            remaining: 0
                        }
                    )
            })
            .map(|(i, _)| i)
            .expect("new field should exist");
        assert!(
            matches!(new_field_pos, 4 | 6),
            "A002 new field must be adjacent to existing field"
        );
    }

    #[test]
    fn a002_fails_when_no_empty_adjacent_cell() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut hand = vec!["A002".into()];
        let mut p = Player::new(0, 2);
        // Fill all cells adjacent to any possible field position
        // Simpler: just fill all 15 farm cells with non-field content
        for cell in &mut p.farm[1..] {
            cell.tile = Tile::Pasture { id: 0 };
        }
        // Now no empty cell exists for plowing
        let result = play(
            &set,
            &mut hand,
            &mut p,
            "A002",
            CardKind::MinorImprovement,
            0,
            0,
        );
        assert!(
            result.is_err(),
            "A002 should fail when no empty cell available"
        );
    }

    // --- A034 剪定ばさみ (Loppers) ---
    //
    // Contract cases A034-normal / A034-declined (data/bga-card-specs/A034.json
    // review.test_case_ids; end-to-end in tests/card_scenarios/band_a.rs)
    // at effect scope: a fence-building action by the owner, then the
    // optional exchange of 1 wood + 1 stock fence for 2 food and 1 point.
    // The fence payment moves onto the shared `fences_paid` ledger
    // (built 4 + paid 1 <= 15).

    fn a034_set() -> CardSet {
        CardSet {
            definitions: verified_band_a_cards(),
        }
    }

    /// A034 owner state after the argument's fence-building action, with the
    /// optional exchange resolved (`confirmed = false` declines). Returns
    /// whether the decision was offered at all.
    /// The pre-action snapshot the offer condition reads: the card must
    /// already be in play before the fence-building action (main's
    /// `can_offer_fence_build_exchange` gate, shared with A134/D089).
    fn a034_previous_snapshot() -> Player {
        let mut previous = Player::new(0, 0);
        previous.played_cards.push("A034".into());
        previous
    }

    fn a034_after_fence_build(
        player: &mut Player,
        built_fences: usize,
        previous: Option<Player>,
        confirmed: bool,
    ) -> bool {
        let mut cards = crate::cards::CardState::default();
        let mut players = vec![player.clone(), Player::new(1, 0)];
        players[0]
            .fences
            .extend((0..built_fences).map(|i| (i as u8, 0u8)));
        let mut pending: Option<crate::pending::PendingDecision> = None;
        crate::card_events::dispatch_after_worker_with_previous(
            &a034_set(),
            0,
            Space::Fencing,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut std::collections::BTreeMap::new(),
            1,
            0,
            &std::collections::BTreeSet::new(),
            &mut std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut 64u32,
            &mut std::collections::BTreeMap::new(),
            &mut std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut pending,
            false,
            &mut std::collections::BTreeMap::new(),
            previous,
            None,
            None,
            0,
            Vec::new(),
        )
        .expect("A034 dispatch must succeed");
        let offered = pending.is_some();
        if let Some(decision) = pending {
            crate::card_events::apply_after_worker_optional_decision(
                &decision,
                &mut players[0],
                &mut std::collections::BTreeMap::new(),
                &mut std::collections::BTreeMap::new(),
                None,
                1,
                confirmed,
            )
            .expect("A034 optional decision resolution applies");
        }
        *player = players[0].clone();
        offered
    }

    fn a034_owner(wood: u32) -> Player {
        let mut p = Player::new(0, 0);
        p.played_cards.push("A034".into());
        p.supply.wood = wood;
        p
    }

    /// A034-normal: setup wood 1, the action builds fences, exchange accepted
    /// -> wood -1, food +2, points +1, and the fence MATERIAL payment lands on
    /// the shared ledger (fences_paid 1).
    #[test]
    fn a034_normal_exchanges_wood_and_fence_for_food_and_point() {
        let mut p = a034_owner(1);
        let offered = a034_after_fence_build(&mut p, 4, Some(a034_previous_snapshot()), true);
        assert!(offered, "an affordable exchange must be offered");
        assert_eq!(p.supply.wood, 0, "1 wood paid");
        assert_eq!(p.supply.food, 2, "2 food received");
        assert_eq!(p.bonus_points, 1, "1 bonus point received");
        assert_eq!(p.fences.len(), 4, "the built fences stay put");
        assert_eq!(p.fences_paid, 1, "one unbuilt fence material paid");
        assert_eq!(
            p.fence_budget_used(),
            5,
            "built 4 + paid 1 share the 15 budget"
        );
        assert_eq!(p.fence_materials_remaining(), 10);
    }

    /// A034-declined: the owner can exchange but declines -> wood_delta 0 and
    /// no ledger movement.
    #[test]
    fn a034_declined_keeps_wood_and_fence() {
        let mut p = a034_owner(1);
        let offered = a034_after_fence_build(&mut p, 4, Some(a034_previous_snapshot()), false);
        assert!(
            offered,
            "a decline is a real choice, so the offer must exist"
        );
        assert_eq!(p.supply.wood, 1, "a decline pays nothing");
        assert_eq!(p.supply.food, 0, "a decline receives nothing");
        assert_eq!(p.bonus_points, 0, "a decline scores nothing");
        assert_eq!(p.fences_paid, 0, "a decline pays no fence material");
    }

    /// Without a fence BUILD the effect must not fire at all (the snapshot
    /// shows no growth), so nothing is offered.
    #[test]
    fn a034_not_offered_without_a_fence_build() {
        let mut p = a034_owner(1);
        let before = p.clone();
        let offered = a034_after_fence_build(&mut p, 0, Some(before), true);
        assert!(!offered, "no fence built -> no exchange offered");
        assert_eq!(p.supply.wood, 1);
        assert_eq!(p.supply.food, 0);
        assert_eq!(p.fences_paid, 0);
    }

    /// Unpayable costs are indistinguishable from a decline: with no wood the
    /// decision is never created.
    #[test]
    fn a034_not_offered_without_wood() {
        let mut p = a034_owner(0);
        let offered = a034_after_fence_build(&mut p, 4, Some(a034_previous_snapshot()), true);
        assert!(!offered, "no wood -> no exchange offered");
        assert_eq!(p.fences_paid, 0);
    }

    /// The 15-segment budget is shared: after building all 15 there is no
    /// unbuilt material left, so the exchange cannot pay its fence.
    #[test]
    fn a034_not_offered_when_the_fence_budget_is_exhausted() {
        let mut p = a034_owner(3);
        p.fences.extend((0..15).map(|i| (i as u8, 0u8)));
        let previous = a034_previous_snapshot(); // the action built all 15
        let offered = a034_after_fence_build(&mut p, 15, Some(previous), true);
        assert!(
            !offered,
            "15 built segments leave no unbuilt material to pay"
        );
        assert_eq!(p.fence_materials_remaining(), 0);
    }

    /// Every fence-building action offers the exchange again (`every_use`),
    /// and each payment lowers the usable budget by one.
    #[test]
    fn a034_fires_on_each_fence_building_action() {
        let mut p = a034_owner(3);
        assert!(a034_after_fence_build(
            &mut p,
            4,
            Some(a034_previous_snapshot()),
            true
        ));
        assert_eq!((p.fences_paid, p.fence_budget_used()), (1, 5));
        // A second building action (0 -> 8 standing) fires once more.
        let previous = a034_previous_snapshot();
        assert!(a034_after_fence_build(&mut p, 8, Some(previous), true));
        assert_eq!(p.supply.wood, 1, "two wood paid");
        assert_eq!(p.supply.food, 4, "2 food per exchange");
        assert_eq!(p.bonus_points, 2, "1 point per exchange");
        assert_eq!(p.fences_paid, 2, "two materials paid");
        assert_eq!(p.fence_budget_used(), 10, "built 8 + paid 2");
        assert_eq!(p.fence_materials_remaining(), 5, "15 - 10 used");
    }

    /// The ledger condition column is 職業2: with fewer than two played
    /// occupations the card cannot be played (spec prerequisites corrected to
    /// `occupation_count: 2`, A008 precedent).
    #[test]
    fn a034_requires_two_occupations() {
        let set = a034_set();
        let card = set.definition("A034").expect("A034 must exist");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)], "cost 1 wood");
        assert_eq!(card.points, 0, "0 printed points");
        assert_eq!(
            card.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::AfterFenceBuildExchange {
                    wood_amount: 1,
                    fence_amount: 1,
                    food_amount: 2,
                    points: 1,
                },
            ],
            "the spec effect with the corrected prerequisite"
        );

        // 0 occupations: unplayable.
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        let mut hand = vec!["A034".into()];
        assert!(
            play(
                &set,
                &mut hand,
                &mut p,
                "A034",
                CardKind::MinorImprovement,
                1,
                0
            )
            .is_err(),
            "0 occupations must block A034"
        );

        // 1 occupation: still unplayable.
        p.played_cards.push("A117".into());
        assert!(
            play(
                &set,
                &mut hand,
                &mut p,
                "A034",
                CardKind::MinorImprovement,
                1,
                0
            )
            .is_err(),
            "1 occupation must block A034"
        );

        // 2 occupations: playable for the 1-wood cost.
        p.played_cards.push("A101".into());
        play(
            &set,
            &mut hand,
            &mut p,
            "A034",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .expect("2 occupations must allow A034");
        assert_eq!(p.supply.wood, 0, "1 wood cost paid");
        assert_eq!(p.played_cards.last().map(String::as_str), Some("A034"));
    }

    /// A non-owner never receives the offer, and the effect never fires for a
    /// player without the card.
    #[test]
    fn a034_only_the_owner_benefits() {
        let mut p = Player::new(0, 0);
        let offered = a034_after_fence_build(&mut p, 4, Some(a034_previous_snapshot()), true);
        assert!(!offered, "without A034 in play nothing is offered");
        assert_eq!(p.fences_paid, 0);
    }

    fn a055_test_game() -> crate::model::Game {
        use crate::model::{Config, Game};
        let mut definitions: Vec<_> = verified_band_a_cards()
            .into_iter()
            .filter(|c| c.id == "A055" || c.id == "A016")
            .collect();
        let mut seat0_hand = vec!["A055".to_owned(), "A016".to_owned()];
        let mut seat1_hand = Vec::new();
        for i in 0..14 {
            let id = format!("M_A055_{i}");
            definitions.push(CardDefinition {
                use_limit: None,
                id: id.clone(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
            if i < 5 {
                seat0_hand.push(id);
            } else if i < 12 {
                seat1_hand.push(id);
            }
        }
        for i in 0..14 {
            let id = format!("O_A055_{i}");
            definitions.push(CardDefinition {
                use_limit: None,
                id: id.clone(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
            if i < 7 {
                seat0_hand.push(id);
            } else {
                seat1_hand.push(id);
            }
        }
        Game::with_cards_and_hands(
            Config {
                seed: 7, // round 1 reveals MajorImprovement
                ..Config::default()
            },
            CardSet { definitions },
            vec![seat0_hand, seat1_hand],
        )
        .unwrap()
    }

    #[test]
    fn a055_self_minor_major_and_no_double_fire() {
        use crate::engine::{Action, Detail};
        let mut game = a055_test_game();
        game.public.players[0].supply.wood = 2;
        game.public.players[0].supply.clay = 4;
        game.public.players[0].supply.food = 0;

        // 1) Playing A055 itself via MeetingPlace pays 1 wood + 1 clay and grants 1 food from A055 (MeetingPlace has 0 food in round 1).
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "A055".into(),
            },
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.wood, 1);
        assert_eq!(game.public.players[0].supply.clay, 3);
        assert_eq!(game.public.players[0].supply.food, 1);

        // Opponent plays a filler worker action so seat 0 acts next.
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.food, 1);

        // 2) Seat 0 plays another MinorImprovement (A016) via MajorImprovement: +1 food from A055 (no double fire).
        game.apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "A016".into(),
            },
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.food, 2);

        // Opponent takes Forest.
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();

        // Advance to round 2 so workers are back.
        assert_eq!(game.public.round, 2);

        // 3) Seat 0 builds a MajorImprovement (Fireplace2, cost 2 clay): +1 food from A055.
        // Clay trace: 4 start - 1 (A055) + 1 (A016 OnPlayGain) - 2 (Fireplace2) = 2.
        game.apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::Buy {
                improvement: Improvement::Fireplace2,
                instant_bake: 0,
            },
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.clay, 2);
        assert_eq!(game.public.players[0].supply.food, 3);
    }

    #[test]
    fn a055_ignores_occupations_and_opponent_improvements_and_survives_save_load() {
        use crate::engine::{Action, Detail};
        use crate::model::Game;
        let mut game = a055_test_game();
        game.public.players[0].supply.wood = 1;
        game.public.players[0].supply.clay = 4; // 1 for A055 + 3 for Fireplace3
        game.public.players[0].supply.food = 0;
        game.public.players[1].supply.clay = 2;

        // Seat 0 plays A055 (+1 from A055, MeetingPlace has 0 food in round 1).
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "A055".into(),
            },
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.food, 1);

        // Opponent (seat 1) builds a MajorImprovement: seat 0 gets 0 food.
        game.apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::Buy {
                improvement: Improvement::Fireplace2,
                instant_bake: 0,
            },
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.food, 1);

        // Seat 0 plays an Occupation via Lessons: does NOT trigger A055.
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "O_A055_0".into(),
            },
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.food, 1);

        // Opponent takes DayLaborer to finish round 1, then save/load and verify A055 still triggers after reload.
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.round, 2);

        let saved = serde_json::to_string(&game).unwrap();
        let mut reloaded: Game = serde_json::from_str(&saved).unwrap();
        assert_eq!(reloaded.state_hash(), game.state_hash());

        // Seat 0 took MeetingPlace, so seat 0 goes first in round 2.
        reloaded
            .apply(Action {
                space: Space::MajorImprovement,
                detail: Detail::Buy {
                    improvement: Improvement::Fireplace3,
                    instant_bake: 0,
                },
            })
            .unwrap();
        assert_eq!(reloaded.public.players[0].supply.food, 2);
    }
    fn a033_game_at_round(round: u8, fill_all_spaces: bool) -> crate::model::Game {
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).expect("verified 2-player set");
        let a033 = verified_band_a_cards()
            .into_iter()
            .find(|c| c.id == "A033")
            .expect("A033 must be registered in band A");
        set.definitions.push(a033);

        let mut hand0: Vec<String> = vec!["A033".to_owned()];
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement && hand0.len() < 7 && card.id != "A033" {
                hand0.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand0.len() < 14 {
                hand0.push(card.id.clone());
            }
        }

        let mut hand1: Vec<String> = Vec::new();
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand1.len() < 7 && !hand0.contains(&card.id) {
                hand1.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement
                && hand1.len() < 14
                && !hand0.contains(&card.id)
            {
                hand1.push(card.id.clone());
            }
        }

        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 1324,
                additional_action_space_enabled: false,
            },
            set,
            vec![hand0, hand1],
            0,
        )
        .expect("A033 test game");
        game.public.round = round;
        if fill_all_spaces {
            for cell in &mut game.public.players[0].farm {
                if matches!(cell.tile, Tile::Empty) {
                    cell.tile = Tile::Field {
                        crop: None,
                        remaining: 0,
                    };
                }
            }
        }
        game
    }

    fn four_player_band_a_game(card_id: &str) -> crate::model::Game {
        use crate::cards::verified_basic_card_set;
        use crate::model::{Config, Game};
        use std::collections::BTreeSet;

        let mut definitions = verified_basic_card_set(2).expect("basic set").definitions;
        let mut seen: BTreeSet<String> = definitions.iter().map(|c| c.id.clone()).collect();
        for card in verified_band_a_cards() {
            if seen.insert(card.id.clone()) {
                definitions.push(card);
            }
        }
        let set = CardSet { definitions };
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();

        let mut hands = vec![Vec::new(); 4];
        hands[0].push(card_id.to_string());
        let mut m_idx = 0;
        let mut o_idx = 0;
        for hand in &mut hands {
            while hand
                .iter()
                .filter(|id| {
                    set.definition(id)
                        .is_some_and(|c| c.kind == CardKind::MinorImprovement)
                })
                .count()
                < 7
            {
                let id = &minors[m_idx];
                m_idx += 1;
                if id != card_id {
                    hand.push(id.clone());
                }
            }
            while hand
                .iter()
                .filter(|id| {
                    set.definition(id)
                        .is_some_and(|c| c.kind == CardKind::Occupation)
                })
                .count()
                < 7
            {
                let id = &occs[o_idx];
                o_idx += 1;
                if id != card_id {
                    hand.push(id.clone());
                }
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 4,
                seed: 1,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("4-player game");
        game.cards.hands[0].retain(|id| id != card_id);
        game.public.players[0]
            .played_cards
            .push(card_id.to_string());
        game
    }

    #[test]
    fn a033_definition_matches_spec_and_validates_for_2_to_4_players() {
        let a033 = verified_band_a_cards()
            .into_iter()
            .find(|c| c.id == "A033")
            .expect("A033 must be registered in band A");
        assert_eq!(a033.kind, CardKind::MinorImprovement);
        assert!(a033.cost.is_empty());
        assert_eq!(a033.points, 0);
        assert_eq!(a033.post_play, PostPlayDestination::PlayedArea);
        assert!(a033.effects.iter().any(|e| matches!(
            e,
            CardEffect::Prerequisite {
                rule: CardRequirement::FarmyardAllUsed
            }
        )));
        assert!(a033.effects.iter().any(|e| matches!(
            e,
            CardEffect::OnPlayGainPerRemainingRound {
                good: Good::Food,
                amount: 2,
                bonus_points: 1
            }
        )));
        assert!(!a033.effects.iter().any(|e| matches!(
            e,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(_) | CardRequirement::MaximumPlayers(_)
            }
        )));
        // Keep A033 out of verified_basic_card_set(2) so baseline preset hashes stay stable.
        let mut preset = verified_basic_card_set(2).expect("verified basic preset");
        assert!(preset.definition("A033").is_none());
        // Adding A033 to a full 2-player set must pass CardSet::validate.
        preset.definitions.push(a033);
        assert!(
            preset.validate(2).is_ok(),
            "A033 must pass CardSet::validate inside a full card pool"
        );
    }

    #[test]
    fn a033_prerequisite_requires_all_farmyard_spaces_used() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let a033 = set.definition("A033").expect("A033");
        let mut p = Player::new(0, 0);
        assert!(
            !prerequisites_met(&set, a033, &p, 9),
            "default farmyard has unused spaces"
        );
        // Fill 14 of 15 spaces; leaving one empty cell (even with clay_tokens) fails.
        for cell in p.farm.iter_mut().take(14) {
            if matches!(cell.tile, Tile::Empty) {
                cell.tile = Tile::Field {
                    crop: None,
                    remaining: 0,
                };
            }
        }
        p.farm[14].clay_tokens = 1;
        assert!(
            !prerequisites_met(&set, a033, &p, 9),
            "empty space with clay token is still unused"
        );
        // An unfenced stable on the final empty space makes all 15 spaces used.
        p.farm[14].stable = true;
        assert!(
            prerequisites_met(&set, a033, &p, 9),
            "unfenced stable counts as a used farmyard space"
        );
    }

    #[test]
    fn a033_grants_food_and_bonus_points_by_remaining_rounds() {
        use crate::engine::{Action, Detail};

        // Rejected when farmyard still has unused spaces.
        let mut blocked = a033_game_at_round(9, false);
        let err = blocked.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "A033".to_owned(),
            },
        });
        assert!(err.is_err(), "A033 must fail when farmyard is not all used");

        // Check multiple rounds: (round, expected_remaining_rounds, expected_food, expected_vp).
        for (round, expected_food, expected_vp) in [
            (1u8, 26u32, 13i32),
            (9u8, 10u32, 5i32),
            (13u8, 2u32, 1i32),
            (14u8, 0u32, 0i32),
        ] {
            let mut game = a033_game_at_round(round, true);
            let food_before = game.public.players[0].supply.food;
            let meeting_food = game
                .public
                .accumulations
                .get(&Space::MeetingPlace)
                .copied()
                .unwrap_or(0);
            let score_before = crate::score::score(&game.public.players[0]).total;

            game.apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "A033".to_owned(),
                },
            })
            .unwrap_or_else(|e| panic!("A033 play at round {round} failed: {e}"));

            let p0 = &game.public.players[0];
            assert!(p0.played_cards.iter().any(|id| id == "A033"));
            assert_eq!(
                p0.supply.food,
                food_before + meeting_food + expected_food,
                "round {round} food gain mismatch"
            );
            assert_eq!(
                p0.bonus_points, expected_vp,
                "round {round} bonus_points mismatch"
            );
            let score_after = crate::score::score(p0);
            assert_eq!(
                score_after.categories.get("bonus_points"),
                Some(&expected_vp)
            );
            assert_eq!(
                score_after.total,
                score_before + expected_vp,
                "round {round} total score delta mismatch"
            );
        }
    }

    #[test]
    fn a033_save_load_replay_preserves_food_bonus_points_and_hash() {
        use crate::engine::{Action, Detail};
        use crate::model::Game;

        let mut game = a033_game_at_round(9, true);
        let food_before = game.public.players[0].supply.food;
        let meeting_food = game
            .public
            .accumulations
            .get(&Space::MeetingPlace)
            .copied()
            .unwrap_or(0);

        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "A033".to_owned(),
            },
        })
        .expect("A033 play at round 9");

        let hash_before = game.state_hash();
        let json = serde_json::to_string(&game).expect("serialize game after A033");
        let reloaded: Game = serde_json::from_str(&json).expect("deserialize game after A033");

        assert_eq!(reloaded.state_hash(), hash_before);
        assert_eq!(
            reloaded.public.players[0].supply.food,
            food_before + meeting_food + 10
        );
        assert_eq!(reloaded.public.players[0].bonus_points, 5);
        assert!(reloaded.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "A033"));
        assert_eq!(
            crate::score::score(&reloaded.public.players[0]).total,
            crate::score::score(&game.public.players[0]).total
        );
    }

    #[test]
    fn a166_haydryer_buys_cattle_with_pasture_discount_and_placement() {
        use crate::breeding::BreedingPlan;
        use crate::engine::AnimalPlan;
        use crate::harvest::FeedingPlan;

        let mut game = four_player_band_a_game("A166");
        game.public.round = 4;
        // 2 pastures -> cost = 4 - 2 = 2 food.
        game.public.players[0].farm[1].tile = Tile::Pasture { id: 0 };
        game.public.players[0].farm[2].tile = Tile::Pasture { id: 1 };
        game.public.players[0].pastures = vec![
            Pasture {
                id: 0,
                cells: vec![1],
                animal: None,
                quantity: 0,
            },
            Pasture {
                id: 1,
                cells: vec![2],
                animal: None,
                quantity: 0,
            },
        ];
        // Also add an empty stable on cell 3 (not farm[0] or farm[5]).
        game.public.players[0].farm[3].stable = true;
        // Enough food for A166 (2) + feeding (4).
        game.public.players[0].supply.food = 6;
        for player in game.public.players.iter_mut().skip(1) {
            player.supply.food = 4;
        }

        let mut feeding = vec![FeedingPlan::default(); 4];
        // Explicitly place into pasture 1 (not pasture 0).
        feeding[0].a166_cattle_buy = Some(AnimalPlan {
            animal: Animal::Cattle,
            to_pastures: vec![(1, 1)],
            to_stables: vec![],
            pet: false,
            cook: 0,
            discard: 0,
            to_cards: vec![],
        });
        let breeding = vec![
            BreedingPlan {
                births: Vec::new(),
                before_birth: None,
                e090_plows: 0,
            };
            4
        ];
        game.harvest(&feeding, &breeding).expect("a166 harvest");

        assert_eq!(game.public.players[0].supply.food, 0);
        assert_eq!(game.public.players[0].animal_count(Animal::Cattle), 1);
        assert_eq!(game.public.players[0].pastures[0].quantity, 0);
        assert_eq!(game.public.players[0].pastures[1].quantity, 1);
        assert_eq!(
            game.public.players[0].pastures[1].animal,
            Some(Animal::Cattle)
        );
    }

    #[test]
    fn a166_haydryer_free_with_four_pastures_and_declined_or_unaffordable() {
        use crate::breeding::BreedingPlan;
        use crate::engine::AnimalPlan;
        use crate::harvest::FeedingPlan;

        // 4 pastures -> 0 food cost, placed in empty stable on cell 4.
        let mut game = four_player_band_a_game("A166");
        game.public.round = 4;
        for idx in 1..=4 {
            game.public.players[0].farm[idx].tile = Tile::Pasture {
                id: (idx - 1) as u8,
            };
            game.public.players[0].pastures.push(Pasture {
                id: (idx - 1) as u8,
                cells: vec![idx],
                animal: None,
                quantity: 0,
            });
        }
        game.public.players[0].farm[6].stable = true;
        game.public.players[0].supply.food = 4; // only enough for feeding
        for player in game.public.players.iter_mut().skip(1) {
            player.supply.food = 4;
        }

        let mut feeding = vec![FeedingPlan::default(); 4];
        feeding[0].a166_cattle_buy = Some(AnimalPlan {
            animal: Animal::Cattle,
            to_pastures: vec![],
            to_stables: vec![6],
            pet: false,
            cook: 0,
            discard: 0,
            to_cards: vec![],
        });
        let breeding = vec![
            BreedingPlan {
                births: Vec::new(),
                before_birth: None,
                e090_plows: 0,
            };
            4
        ];
        game.harvest(&feeding, &breeding).expect("free cattle buy");
        assert_eq!(game.public.players[0].supply.food, 0);
        assert_eq!(
            game.public.players[0].farm[6].stable_animal,
            Some(Animal::Cattle)
        );

        // Declining purchase (None) buys nothing.
        let mut declined_game = four_player_band_a_game("A166");
        declined_game.public.round = 4;
        for player in &mut declined_game.public.players {
            player.supply.food = 4;
        }
        declined_game
            .harvest(
                &vec![FeedingPlan::default(); 4],
                &vec![
                    BreedingPlan {
                        births: Vec::new(),
                        before_birth: None,
                        e090_plows: 0,
                    };
                    4
                ],
            )
            .expect("declined purchase");
        assert_eq!(
            declined_game.public.players[0].animal_count(Animal::Cattle),
            0
        );

        // Unaffordable purchase (0 pastures => cost 4, only 3 food) returns Err.
        let mut poor_game = four_player_band_a_game("A166");
        poor_game.public.round = 4;
        poor_game.public.players[0].supply.food = 3;
        poor_game.public.players[0].farm[1].stable = true;
        let mut poor_feeding = vec![FeedingPlan::default(); 4];
        poor_feeding[0].a166_cattle_buy = Some(AnimalPlan {
            animal: Animal::Cattle,
            to_pastures: vec![],
            to_stables: vec![1],
            pet: false,
            cook: 0,
            discard: 0,
            to_cards: vec![],
        });
        assert!(poor_game
            .harvest(
                &poor_feeding,
                &vec![
                    BreedingPlan {
                        births: Vec::new(),
                        before_birth: None,
                        e090_plows: 0,
                    };
                    4
                ]
            )
            .is_err());
    }

    /// A166 scenario helper: one cattle purchase plan placed by `to_pastures` / `to_stables`.
    fn a166_plan(
        animal: Animal,
        to_pastures: Vec<(u8, u32)>,
        to_stables: Vec<usize>,
    ) -> crate::engine::AnimalPlan {
        crate::engine::AnimalPlan {
            animal,
            to_pastures,
            to_stables,
            pet: false,
            cook: 0,
            discard: 0,
            to_cards: vec![],
        }
    }

    /// A166 scenario helper: feeding plans for four seats, with `buy` on seat 0.
    fn a166_feeding(buy: Option<crate::engine::AnimalPlan>) -> Vec<crate::harvest::FeedingPlan> {
        let mut feeding = vec![crate::harvest::FeedingPlan::default(); 4];
        feeding[0].a166_cattle_buy = buy;
        feeding
    }

    /// A166 scenario helper: no births for any of the four seats.
    fn a166_no_breeding() -> Vec<crate::breeding::BreedingPlan> {
        vec![
            crate::breeding::BreedingPlan {
                births: Vec::new(),
                before_birth: None,
                e090_plows: 0,
            };
            4
        ]
    }

    /// A166 scenario helper: four-player game with A166 played by seat 0 and
    /// `pastures` one-cell pastures. Other seats get enough food to feed.
    fn a166_owner_game(pastures: usize) -> crate::model::Game {
        let mut game = four_player_band_a_game("A166");
        game.public.round = 4;
        for idx in 1..=pastures {
            game.public.players[0].farm[idx].tile = Tile::Pasture {
                id: (idx - 1) as u8,
            };
            game.public.players[0].pastures.push(Pasture {
                id: (idx - 1) as u8,
                cells: vec![idx],
                animal: None,
                quantity: 0,
            });
        }
        for player in game.public.players.iter_mut().skip(1) {
            player.supply.food = 4;
        }
        game
    }

    #[test]
    fn a166_scenario_definition_and_pool_match_the_printed_card() {
        let a166 = verified_band_a_cards()
            .into_iter()
            .find(|c| c.id == "A166")
            .expect("A166 must be registered in band A");
        assert_eq!(a166.kind, CardKind::Occupation);
        assert!(a166.cost.is_empty());
        assert_eq!(a166.points, 0);
        assert_eq!(a166.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            a166.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::HarvestStartBuyAnimalPerPasture {
                    animal: Animal::Cattle,
                    base_food: 4,
                    discount_per_pasture: 1,
                },
            ]
        );
        // 4-player-only eligibility: the unified pool deals A166 at four players alone.
        for players in 2..=4 {
            let pool = crate::cards::card_set_for_game(players, true);
            assert_eq!(
                pool.definition("A166").is_some(),
                players == 4,
                "A166 pool presence at {players}p"
            );
        }
        let preset = verified_basic_card_set(2).expect("verified 2-player preset");
        assert!(preset.definition("A166").is_none());
    }

    #[test]
    fn a166_scenario_playing_grants_nothing_and_buys_nothing() {
        use crate::engine::{Action, Detail};
        use crate::model::Space;

        let mut game = four_player_band_a_game("A166");
        game.public.players[0]
            .played_cards
            .retain(|id| id != "A166");
        game.cards.hands[0].push("A166".to_owned());
        let food_before = game.public.players[0].supply.food;
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "A166".to_owned(),
            },
        })
        .expect("playing A166 via Lessons");
        assert!(game.pending.is_none());
        assert_eq!(game.public.players[0].supply.food, food_before);
        assert_eq!(game.public.players[0].animal_count(Animal::Cattle), 0);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "A166"));
    }

    #[test]
    fn a166_scenario_pasture_count_sets_the_discount_and_floors_at_zero() {
        // 3 pastures -> cost 1: the 5 food are 1 for the purchase plus 4 for feeding.
        let mut three = a166_owner_game(3);
        three.public.players[0].supply.food = 5;
        let feeding = a166_feeding(Some(a166_plan(Animal::Cattle, vec![(0, 1)], vec![])));
        let breeding = a166_no_breeding();
        three
            .harvest(&feeding, &breeding)
            .expect("three pastures: cost 1");
        assert_eq!(three.public.players[0].supply.food, 0);
        assert_eq!(three.public.players[0].animal_count(Animal::Cattle), 1);

        // 5 pastures -> 4 - 5 floors at 0: the purchase is free, the 4 food feed the family.
        let mut five = a166_owner_game(5);
        five.public.players[0].supply.food = 4;
        let feeding = a166_feeding(Some(a166_plan(Animal::Cattle, vec![(0, 1)], vec![])));
        five.harvest(&feeding, &breeding)
            .expect("five pastures: cost floors at 0");
        assert_eq!(five.public.players[0].supply.food, 0);
        assert_eq!(five.public.players[0].animal_count(Animal::Cattle), 1);
    }

    #[test]
    fn a166_scenario_stables_and_animals_do_not_reduce_the_cost() {
        // Two empty stables and a house pet are not pastures: the full 4 food is owed.
        let mut game = a166_owner_game(0);
        game.public.players[0].farm[1].stable = true;
        game.public.players[0].farm[2].stable = true;
        game.public.players[0].pet = Some(Animal::Sheep);
        game.public.players[0].supply.food = 8;
        let feeding = a166_feeding(Some(a166_plan(Animal::Cattle, vec![], vec![1])));
        let breeding = a166_no_breeding();
        game.harvest(&feeding, &breeding)
            .expect("full cost with stables and a pet");
        assert_eq!(game.public.players[0].supply.food, 0);
        assert_eq!(game.public.players[0].animal_count(Animal::Cattle), 1);
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 1);
    }

    #[test]
    fn a166_scenario_pays_food_before_feeding_and_grain_cannot_pay() {
        // Exactly the 4 food owed is enough. The purchase must precede feeding, because
        // the default feeding order would otherwise spend the stored food first.
        let mut paid = a166_owner_game(0);
        paid.public.players[0].farm[1].stable = true;
        paid.public.players[0].supply.food = 4;
        paid.public.players[0].supply.grain = 4;
        let feeding = a166_feeding(Some(a166_plan(Animal::Cattle, vec![], vec![1])));
        let breeding = a166_no_breeding();
        paid.harvest(&feeding, &breeding)
            .expect("exact food pays the purchase before feeding");
        assert_eq!(paid.public.players[0].supply.food, 0);
        assert_eq!(paid.public.players[0].supply.grain, 0);
        assert_eq!(paid.public.players[0].animal_count(Animal::Cattle), 1);

        // Grain is not food: 3 food with 4 grain cannot pay the 4 food owed.
        let mut short = a166_owner_game(0);
        short.public.players[0].farm[1].stable = true;
        short.public.players[0].supply.food = 3;
        short.public.players[0].supply.grain = 4;
        let feeding = a166_feeding(Some(a166_plan(Animal::Cattle, vec![], vec![1])));
        let err = short
            .harvest(&feeding, &breeding)
            .expect_err("grain cannot pay the purchase");
        assert!(
            err.contains("a166 cattle buy exceeds available food"),
            "{err}"
        );
        assert_eq!(short.public.players[0].animal_count(Animal::Cattle), 0);
    }

    #[test]
    fn a166_scenario_only_cattle_can_be_placed_by_the_purchase() {
        let mut game = a166_owner_game(0);
        game.public.players[0].farm[1].stable = true;
        game.public.players[0].supply.food = 8;
        let feeding = a166_feeding(Some(a166_plan(Animal::Sheep, vec![], vec![1])));
        let breeding = a166_no_breeding();
        let err = game
            .harvest(&feeding, &breeding)
            .expect_err("a sheep is not the printed animal");
        assert!(err.contains("a166 cattle buy must place cattle"), "{err}");
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 0);
    }

    #[test]
    fn a166_scenario_non_owner_seat_cannot_buy() {
        // Seat 1 never played A166: its purchase plan is refused, not ignored.
        let mut other = a166_owner_game(0);
        other.public.players[1].farm[1].stable = true;
        let mut feeding = a166_feeding(None);
        feeding[1].a166_cattle_buy = Some(a166_plan(Animal::Cattle, vec![], vec![1]));
        let breeding = a166_no_breeding();
        let err = other
            .harvest(&feeding, &breeding)
            .expect_err("a non-owner cannot buy");
        assert!(
            err.contains("a166 cattle buy requires the printed card"),
            "{err}"
        );
    }

    #[test]
    fn a166_scenario_card_in_hand_does_not_authorise_the_purchase() {
        // Control: the same purchase succeeds once A166 is in play. Only the
        // in-play status differs in the hand case below.
        let mut in_play = a166_owner_game(0);
        in_play.public.players[0].farm[1].stable = true;
        in_play.public.players[0].supply.food = 8;
        let feeding = a166_feeding(Some(a166_plan(Animal::Cattle, vec![], vec![1])));
        let breeding = a166_no_breeding();
        in_play
            .harvest(&feeding, &breeding)
            .expect("the same purchase succeeds once A166 is in play");
        assert_eq!(in_play.public.players[0].animal_count(Animal::Cattle), 1);

        // A166 in hand but not played: the purchase is refused and nothing changes.
        let mut game = four_player_band_a_game("A166");
        game.public.players[0]
            .played_cards
            .retain(|id| id != "A166");
        game.cards.hands[0].push("A166".to_owned());
        game.public.players[0].farm[1].stable = true;
        game.public.players[0].supply.food = 8;
        let feeding = a166_feeding(Some(a166_plan(Animal::Cattle, vec![], vec![1])));
        assert!(game.harvest(&feeding, &breeding).is_err());
        assert_eq!(game.public.players[0].animal_count(Animal::Cattle), 0);
        assert_eq!(game.public.players[0].supply.food, 8);
    }

    #[test]
    fn a166_scenario_purchase_precedes_breeding_in_the_same_harvest() {
        use crate::breeding::{BirthChoice, BirthDestination};

        // One cattle (house pet) plus the purchase forms a pair that breeds this harvest.
        let mut game = a166_owner_game(0);
        game.public.players[0].pet = Some(Animal::Cattle);
        game.public.players[0].farm[1].stable = true;
        game.public.players[0].farm[2].stable = true;
        game.public.players[0].supply.food = 8;
        let feeding = a166_feeding(Some(a166_plan(Animal::Cattle, vec![], vec![1])));
        let mut breeding = a166_no_breeding();
        breeding[0].births = vec![BirthChoice {
            species: Animal::Cattle,
            destination: BirthDestination::Stable(2),
        }];
        game.harvest(&feeding, &breeding)
            .expect("newborn cattle from the purchased pair");
        assert_eq!(game.public.players[0].animal_count(Animal::Cattle), 3);
    }

    #[test]
    fn a166_scenario_without_purchase_a_lone_cattle_cannot_breed() {
        use crate::breeding::{BirthChoice, BirthDestination};

        let mut game = a166_owner_game(0);
        game.public.players[0].pet = Some(Animal::Cattle);
        game.public.players[0].farm[2].stable = true;
        game.public.players[0].supply.food = 4;
        let feeding = a166_feeding(None);
        let mut breeding = a166_no_breeding();
        breeding[0].births = vec![BirthChoice {
            species: Animal::Cattle,
            destination: BirthDestination::Stable(2),
        }];
        assert!(game.harvest(&feeding, &breeding).is_err());
    }

    #[test]
    fn a167_breeder_buyer_grants_animal_by_house_when_room_and_stable_built() {
        use crate::engine::{Action, AnimalPlan, Detail};
        use crate::pending::{PendingKind, PendingResolution};

        let a167 = verified_band_a_cards()
            .into_iter()
            .find(|card| card.id == "A167")
            .expect("A167 must be registered in band A");
        assert!(a167.cost.is_empty(), "A167 has no printed play cost");

        for (house, expected_animal) in [
            (House::Wood, Animal::Sheep),
            (House::Clay, Animal::Boar),
            (House::Stone, Animal::Cattle),
        ] {
            let mut game = four_player_band_a_game("A167");
            game.public.players[0].house = house;
            game.public.players[0].supply.wood = 10;
            game.public.players[0].supply.clay = 10;
            game.public.players[0].supply.stone = 10;
            game.public.players[0].supply.reed = 5;
            assert!(game.pending.is_none(), "no A167 bonus before construction");
            assert_eq!(game.public.players[0].animal_count(expected_animal), 0);
            // The threshold boundary is exactly one room plus one stable in the
            // same worker action; their normal construction costs are still paid.
            let action = Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![1],
                    stables: vec![2],
                },
            };
            game.apply_with_decisions(action)
                .expect("build room and stable");
            let player = &game.public.players[0];
            assert_eq!(player.supply.wood, if house == House::Wood { 3 } else { 8 });
            assert_eq!(
                player.supply.clay,
                if house == House::Clay { 5 } else { 10 }
            );
            assert_eq!(
                player.supply.stone,
                if house == House::Stone { 5 } else { 10 }
            );
            assert_eq!(player.supply.reed, 3);
            assert_eq!(player.animal_count(expected_animal), 0);
            let pending = game
                .pending
                .as_ref()
                .expect("A167 should trigger after the construction action");
            assert!(matches!(
                &pending.kind,
                PendingKind::ChooseAnimalPlacement {
                    source_card,
                    animal,
                    amount: 1,
                } if source_card == "A167" && *animal == expected_animal
            ));

            game.resolve_pending_and_resume(PendingResolution::ChooseAnimalPlacement {
                plan: AnimalPlan {
                    animal: expected_animal,
                    to_pastures: vec![],
                    to_stables: vec![2],
                    pet: false,
                    cook: 0,
                    discard: 0,
                    to_cards: vec![],
                },
            })
            .expect("resolve A167 placement");

            assert_eq!(
                game.public.players[0].animal_count(expected_animal),
                1,
                "expected 1 {expected_animal:?} for {house:?} house"
            );
            assert_eq!(
                game.public.players[0].farm[2].stable_animal,
                Some(expected_animal)
            );
        }
    }

    #[test]
    fn a167_breeder_buyer_does_not_fire_on_room_only_or_stable_only() {
        use crate::engine::{Action, Detail};

        // Room only (0 stables) -> no A167 trigger.
        let mut room_only = four_player_band_a_game("A167");
        room_only.public.players[0].supply.wood = 10;
        room_only.public.players[0].supply.reed = 5;
        room_only
            .apply(Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![1],
                    stables: vec![],
                },
            })
            .expect("room only");
        assert!(room_only.pending.is_none());
        assert_eq!(room_only.public.players[0].animal_count(Animal::Sheep), 0);

        // Stable only (0 rooms) -> no A167 trigger.
        let mut stable_only = four_player_band_a_game("A167");
        stable_only.public.players[0].supply.wood = 10;
        stable_only
            .apply(Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![],
                    stables: vec![2],
                },
            })
            .expect("stable only");
        assert!(stable_only.pending.is_none());
        assert_eq!(stable_only.public.players[0].animal_count(Animal::Sheep), 0);
    }

    #[test]
    fn a165_pig_breeder_definition_matches_spec_and_pool_eligibility() {
        let a165 = verified_band_a_cards()
            .into_iter()
            .find(|c| c.id == "A165")
            .expect("A165 must be registered in band A");
        assert_eq!(a165.kind, CardKind::Occupation);
        assert!(a165.cost.is_empty());
        assert_eq!(a165.points, 0);
        assert_eq!(a165.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            a165.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::OnPlayGainAnimal {
                    animal: Animal::Boar,
                    amount: 1,
                },
            ]
        );
        // Spec eligibility (2p/3p: no, 4p: yes) is carried by the base ledger,
        // so the unified pool deals A165 only at four players.
        for players in 2..=4 {
            let pool = crate::cards::card_set_for_game(players, true);
            assert_eq!(
                pool.definition("A165").is_some(),
                players == 4,
                "A165 pool presence at {players}p"
            );
        }
        // Keep A165 out of verified_basic_card_set(2) so baseline preset hashes
        // stay stable.
        let preset = verified_basic_card_set(2).expect("verified 2-player preset");
        assert!(preset.definition("A165").is_none());
    }

    #[test]
    fn a165_pig_breeder_gains_one_boar_on_play() {
        use crate::engine::{Action, Detail};

        // four_player_band_a_game puts the card in play; move it back into the
        // hand so the real Lessons play path applies the on-play gain.
        let mut game = four_player_band_a_game("A165");
        game.public.players[0]
            .played_cards
            .retain(|id| id != "A165");
        game.cards.hands[0].push("A165".to_owned());
        assert_eq!(game.public.players[0].animal_count(Animal::Boar), 0);

        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "A165".to_owned(),
            },
        })
        .expect("playing A165 via Lessons");
        assert!(game.pending.is_none());
        // The default board has no pasture and no stable, so the boar takes the
        // free pet slot (animal_count includes the house animal).
        assert_eq!(game.public.players[0].animal_count(Animal::Boar), 1);
        // The round-12-end breed registers only through the round-end boundary;
        // playing the card alone grants exactly the printed boar.
        assert!(game.public.players[0]
            .special_ops
            .round_end_extra_breeds
            .is_empty());
    }

    #[test]
    fn a165_pig_breeder_breeds_once_at_round_12_end() {
        let mut game = four_player_band_a_game("A165");
        game.public.round = 12;
        // A 2-cell fenced pasture (capacity 4) holding exactly 2 boars.
        game.public.players[0].farm[1].tile = Tile::Pasture { id: 0 };
        game.public.players[0].farm[2].tile = Tile::Pasture { id: 1 };
        game.public.players[0].pastures.push(Pasture {
            id: 0,
            cells: vec![1, 2],
            animal: Some(Animal::Boar),
            quantity: 2,
        });

        game.resolve_round_end_extra_breeds_for_owners()
            .expect("A165 round-12-end breed");
        assert_eq!(game.public.players[0].animal_count(Animal::Boar), 3);
        assert_eq!(game.public.players[0].pastures[0].quantity, 3);
        let rule = &game.public.players[0].special_ops.round_end_extra_breeds[0];
        assert_eq!(rule.card_id, "A165");
        assert!(rule.triggered);

        // Re-running the boundary does not breed again (once per game).
        game.resolve_round_end_extra_breeds_for_owners()
            .expect("idempotent second boundary");
        assert_eq!(game.public.players[0].animal_count(Animal::Boar), 3);
    }

    #[test]
    fn a165_pig_breeder_skips_round_11_threshold_and_full_farm() {
        // Round 11: the trigger round is 12 only.
        let mut early = four_player_band_a_game("A165");
        early.public.round = 11;
        early.public.players[0].pastures.push(Pasture {
            id: 0,
            cells: vec![1, 2],
            animal: Some(Animal::Boar),
            quantity: 2,
        });
        early
            .resolve_round_end_extra_breeds_for_owners()
            .expect("round 11 boundary");
        assert_eq!(early.public.players[0].animal_count(Animal::Boar), 2);

        // Fewer than 2 boars: the breed needs the normal breeding minimum.
        let mut thin = four_player_band_a_game("A165");
        thin.public.round = 12;
        thin.public.players[0].pastures.push(Pasture {
            id: 0,
            cells: vec![1, 2],
            animal: Some(Animal::Boar),
            quantity: 1,
        });
        thin.resolve_round_end_extra_breeds_for_owners()
            .expect("round 12 boundary with 1 boar");
        assert_eq!(thin.public.players[0].animal_count(Animal::Boar), 1);

        // At threshold but no room: a full 1-cell pasture (capacity 2) with the
        // pet slot occupied leaves no legal housing, so nothing breeds (never a
        // discard).
        let mut full = four_player_band_a_game("A165");
        full.public.round = 12;
        full.public.players[0].pastures.push(Pasture {
            id: 0,
            cells: vec![1],
            animal: Some(Animal::Boar),
            quantity: 2,
        });
        full.public.players[0].pet = Some(Animal::Sheep);
        full.resolve_round_end_extra_breeds_for_owners()
            .expect("round 12 boundary without room");
        assert_eq!(full.public.players[0].animal_count(Animal::Boar), 2);

        // A player without A165 never gets the rule registered.
        let mut unowned = four_player_band_a_game("A166");
        unowned.public.round = 12;
        unowned.public.players[0].pastures.push(Pasture {
            id: 0,
            cells: vec![1, 2],
            animal: Some(Animal::Boar),
            quantity: 2,
        });
        unowned
            .resolve_round_end_extra_breeds_for_owners()
            .expect("round 12 boundary without A165");
        assert!(unowned.public.players[0]
            .special_ops
            .round_end_extra_breeds
            .is_empty());
    }

    #[test]
    fn a168_animal_trainer_offers_optional_animal_buy_after_lessons() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};
        use crate::pending::PendingResolution;

        let mut set = verified_basic_card_set(2).unwrap();
        let a168 = verified_band_a_cards()
            .into_iter()
            .find(|c| c.id == "A168")
            .unwrap();
        let replace_idx = set
            .definitions
            .iter()
            .position(|c| c.kind == CardKind::Occupation)
            .unwrap();
        set.definitions[replace_idx] = a168;
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        let mut p0_occs: Vec<String> = vec!["A168".into()];
        p0_occs.extend(
            occs.iter()
                .filter(|id| id.as_str() != "A168")
                .take(6)
                .cloned(),
        );
        let p1_occs: Vec<String> = occs
            .iter()
            .filter(|id| !p0_occs.contains(id))
            .take(7)
            .cloned()
            .collect();
        let mut p0_hand = minors[..7].to_vec();
        p0_hand.extend(p0_occs.clone());
        let mut p1_hand = minors[7..14].to_vec();
        p1_hand.extend(p1_occs);
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 168,
                ..Config::default()
            },
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .unwrap();
        game.public.players[0].supply.set(Good::Food, 5);
        game.apply_with_plans(
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "A168".into(),
                },
            },
            None,
            None,
            &crate::harvest::SimpleHarvestDetails,
        )
        .expect("playing A168 via Lessons pauses for optional animal buy");
        assert!(game.pending.is_some());
        let food_before = game.public.players[0].supply.get(Good::Food);
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "animal": "boar" }),
        })
        .expect("buying 1 boar for 1 food via A168 succeeds");
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_before - 1
        );
        assert_eq!(game.public.players[0].animal_count(Animal::Boar), 1);
    }

    #[test]
    fn a147_animal_dealer_buys_extra_same_animal_after_market() {
        use crate::engine::{Action, AnimalPlan, Detail};
        use crate::model::{Config, Game, RoundCard};
        use crate::pending::PendingResolution;

        let mut set = verified_basic_card_set(2).unwrap();
        let a147 = verified_band_a_cards()
            .into_iter()
            .find(|c| c.id == "A147")
            .unwrap();
        let replace_idx = set
            .definitions
            .iter()
            .position(|c| c.kind == CardKind::Occupation)
            .unwrap();
        set.definitions[replace_idx] = a147;
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        let mut p0_occs: Vec<String> = vec!["A147".into()];
        p0_occs.extend(
            occs.iter()
                .filter(|id| id.as_str() != "A147")
                .take(6)
                .cloned(),
        );
        let p1_occs: Vec<String> = occs
            .iter()
            .filter(|id| !p0_occs.contains(id))
            .take(7)
            .cloned()
            .collect();
        let mut p0_hand = minors[..7].to_vec();
        p0_hand.extend(p0_occs);
        let mut p1_hand = minors[7..14].to_vec();
        p1_hand.extend(p1_occs);
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 147,
                ..Config::default()
            },
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .unwrap();
        game.public.players[0].supply.set(Good::Food, 5);
        game.public.players[0].farm[2].stable = true;
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "A147".into(),
            },
        })
        .expect("playing A147 succeeds");
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        if !game.public.revealed.contains(&RoundCard::SheepMarket) {
            game.public.revealed.push(RoundCard::SheepMarket);
        }
        game.public
            .animal_accumulations
            .insert(Space::SheepMarket, 1);
        let food_before = game.public.players[0].supply.get(Good::Food);
        game.apply_with_plans(
            Action {
                space: Space::SheepMarket,
                detail: Detail::Animals(AnimalPlan {
                    animal: Animal::Sheep,
                    to_pastures: vec![],
                    to_stables: vec![2],
                    pet: false,
                    cook: 0,
                    discard: 0,
                    to_cards: vec![],
                }),
            },
            None,
            None,
            &crate::harvest::SimpleHarvestDetails,
        )
        .expect("SheepMarket triggers A147 optional buy");
        assert!(game.pending.is_some());
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "animal": "sheep" }),
        })
        .expect("buying 1 extra sheep for 1 food via A147 succeeds");
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_before - 1
        );
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 2);
    }

    #[test]
    fn a093_bed_maker_offers_family_growth_after_building_room() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};
        use crate::pending::PendingResolution;

        let mut set = verified_basic_card_set(2).unwrap();
        let a093 = verified_band_a_cards()
            .into_iter()
            .find(|c| c.id == "A093")
            .unwrap();
        let replace_idx = set
            .definitions
            .iter()
            .position(|c| c.kind == CardKind::Occupation)
            .unwrap();
        set.definitions[replace_idx] = a093;
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        let mut p0_occs: Vec<String> = vec!["A093".into()];
        p0_occs.extend(
            occs.iter()
                .filter(|id| id.as_str() != "A093")
                .take(6)
                .cloned(),
        );
        let p1_occs: Vec<String> = occs
            .iter()
            .filter(|id| !p0_occs.contains(id))
            .take(7)
            .cloned()
            .collect();
        let mut p0_hand = minors[..7].to_vec();
        p0_hand.extend(p0_occs);
        let mut p1_hand = minors[7..14].to_vec();
        p1_hand.extend(p1_occs);
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 93,
                ..Config::default()
            },
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .unwrap();
        game.public.players[0].supply.set(Good::Wood, 6);
        game.public.players[0].supply.set(Good::Reed, 2);
        game.public.players[0].supply.set(Good::Grain, 1);
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "A093".into(),
            },
        })
        .expect("playing A093 succeeds");
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        game.apply_with_plans(
            Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![1],
                    stables: vec![],
                },
            },
            None,
            None,
            &crate::harvest::SimpleHarvestDetails,
        )
        .expect("building a room pauses for A093 family growth");
        assert!(game.pending.is_some());
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": true }),
        })
        .expect("confirming A093 pays 1 wood + 1 grain and grows family to 3");
        assert_eq!(game.public.players[0].family, 3);
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 0);
        assert_eq!(game.public.players[0].supply.get(Good::Grain), 0);
    }

    #[test]
    fn a111_wall_builder_places_and_stacks_food_on_next_four_round_spaces() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).unwrap();
        let def = verified_band_a_cards()
            .into_iter()
            .find(|c| c.id == "A111")
            .unwrap();
        set.definitions.push(def);
        set.definitions.sort_by_key(|card| card.id != "A111");
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut cards = set.definitions.iter().filter(|c| c.kind == kind);
            for hand in &mut hands {
                hand.extend(cards.by_ref().take(7).map(|c| c.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 0,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        // Put A111 in play cleanly and give seat 0 wood/reed for 2 rooms.
        game.cards.hands[0].retain(|id| id != "A111");
        game.public.players[0].played_cards.push("A111".into());
        game.public.players[0].supply.wood = 10;
        game.public.players[0].supply.reed = 4;
        let food_before = game.public.players[0].supply.food;

        // Round 1: seat 0 builds a room at farm[1] -> places 1 food on rounds 2,3,4,5.
        game.apply(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![1],
                stables: vec![],
            },
        })
        .unwrap();
        // Finish Round 1.
        for sp in [Space::Forest, Space::ClayPit, Space::ReedBank] {
            game.apply(Action {
                space: sp,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.players[0].supply.food, food_before + 1);

        // Round 2: seat 0 builds a second room at farm[2] -> stacks 1 food on rounds 3,4,5,6.
        game.apply(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![2],
                stables: vec![],
            },
        })
        .unwrap();
        for sp in [Space::Forest, Space::ClayPit, Space::ReedBank] {
            game.apply(Action {
                space: sp,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert_eq!(game.public.round, 3);
        // Round 3 collects BOTH stacked food markers (1 from R1 build + 1 from R2 build).
        assert_eq!(game.public.players[0].supply.food, food_before + 3);
    }

    #[test]
    fn a046_hoof_knife_schedules_food_on_next_two_rounds_after_sheep_market() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, RoundCard};
        let mut set = verified_basic_card_set(2).unwrap();
        let a046 = verified_band_a_cards()
            .into_iter()
            .find(|c| c.id == "A046")
            .unwrap();
        let replace_idx = set
            .definitions
            .iter()
            .position(|c| c.kind == CardKind::MinorImprovement)
            .unwrap();
        set.definitions[replace_idx] = a046;
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "A046")
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        let mut p0_hand = vec!["A046".to_owned()];
        p0_hand.extend(minors.iter().take(6).cloned());
        p0_hand.extend(occs.iter().take(7).cloned());
        let mut p1_hand = Vec::new();
        p1_hand.extend(minors.iter().skip(6).take(7).cloned());
        p1_hand.extend(occs.iter().skip(7).take(7).cloned());
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config::default(),
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .unwrap();
        game.public.players[0].supply.set(Good::Wood, 1);
        game.public.players[0].farm[2].tile = crate::model::Tile::Pasture { id: 1 };
        game.public.players[0]
            .fences
            .extend(crate::model::pasture_border(&[2]));
        game.public.players[0].pastures.push(crate::model::Pasture {
            id: 1,
            cells: vec![2],
            animal: None,
            quantity: 0,
        });
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "A046".into(),
            },
        })
        .expect("playing A046 succeeds");
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        if !game.public.revealed.contains(&RoundCard::SheepMarket) {
            game.public.revealed.push(RoundCard::SheepMarket);
        }
        game.public
            .animal_accumulations
            .insert(Space::SheepMarket, 1);
        game.apply(Action {
            space: Space::SheepMarket,
            detail: Detail::Animals(crate::engine::AnimalPlan {
                animal: Animal::Sheep,
                to_pastures: vec![],
                to_stables: vec![],
                pet: true,
                cook: 0,
                discard: 0,
                to_cards: vec![],
            }),
        })
        .expect("SheepMarket triggers A046 food schedule");
        assert!(game.public.players[0]
            .round_space_deliveries
            .get(&2)
            .is_some_and(|v| v.iter().any(|d| d.card_id == "A046")));
        assert!(game.public.players[0]
            .round_space_deliveries
            .get(&3)
            .is_some_and(|v| v.iter().any(|d| d.card_id == "A046")));
    }

    #[test]
    fn a138_harpooner_is_available_only_for_three_or_four_players() {
        let registry = crate::registry::build_default_registry().unwrap();
        let id = registry.card_id("A138").unwrap();
        for players in 2..=4 {
            let pool = crate::registry::CardPool::new(&registry, players);
            assert_eq!(pool.eligible().contains(&id), players >= 3);
        }
    }

    #[test]
    fn a138_harpooner_offers_optional_wood_for_food_per_person_and_reed() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};
        let mut set = verified_basic_card_set(2).unwrap();
        let mut a138 = verified_band_a_cards()
            .into_iter()
            .find(|c| c.id == "A138")
            .unwrap();
        // The built-in test fixture is two-player only; remove the eligibility
        // guard here to exercise the effect independently of player count.
        a138.effects.retain(|effect| {
            !matches!(
                effect,
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3)
                }
            )
        });
        let replace_idx = set
            .definitions
            .iter()
            .position(|c| c.kind == CardKind::Occupation)
            .unwrap();
        set.definitions[replace_idx] = a138;
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != "A138")
            .map(|c| c.id.clone())
            .collect();
        let mut p0_hand = Vec::new();
        p0_hand.extend(minors.iter().take(7).cloned());
        p0_hand.push("A138".to_owned());
        p0_hand.extend(occs.iter().take(6).cloned());
        let mut p1_hand = Vec::new();
        p1_hand.extend(minors.iter().skip(7).take(7).cloned());
        p1_hand.extend(occs.iter().skip(6).take(7).cloned());
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config::default(),
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .unwrap();
        game.public.players[0].supply.set(Good::Wood, 1);
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "A138".into(),
            },
        })
        .expect("playing A138 succeeds");
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        let food_before = game.public.players[0].supply.get(Good::Food);
        game.apply_with_plans(
            Action {
                space: Space::Fishing,
                detail: Detail::None,
            },
            None,
            None,
            &crate::harvest::SimpleHarvestDetails,
        )
        .expect("Fishing pauses for A138 optional exchange");
        assert!(game.pending.is_some());
        let pending = game.pending.clone().unwrap();
        let food_after_fishing = game.public.players[0].supply.get(Good::Food);
        assert!(food_after_fishing > food_before);
        crate::card_events::apply_after_worker_optional_decision(
            &pending,
            &mut game.public.players[0],
            &mut game.delayed_well,
            &mut game.public.well_food_schedule,
            None,
            game.public.round,
            true,
        )
        .expect("confirming A138 succeeds");
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 0);
        assert_eq!(game.public.players[0].supply.get(Good::Reed), 1);
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_after_fishing + 2
        );
    }

    #[test]
    fn a164_definition_matches_spec_and_is_four_player_only() {
        let a164 = verified_band_a_cards()
            .into_iter()
            .find(|c| c.id == "A164")
            .expect("A164 must be registered in band A");
        assert_eq!(a164.kind, CardKind::Occupation);
        assert!(a164.cost.is_empty());
        assert_eq!(a164.points, 0);
        assert_eq!(a164.post_play, PostPlayDestination::PlayedArea);
        assert!(a164.effects.iter().any(|e| matches!(
            e,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4)
            }
        )));
        // One row per wood accumulation space; every row exchanges 1 wood
        // for 1 sheep and returns the paid wood to the used space.
        let rows: Vec<Space> = a164
            .effects
            .iter()
            .filter_map(|e| match e {
                CardEffect::AfterWorkerSpendAnimalExchange {
                    space,
                    give,
                    give_amount,
                    animal,
                    animal_amount,
                } => {
                    assert_eq!(*give, Good::Wood);
                    assert_eq!(*give_amount, 1);
                    assert_eq!(*animal, Animal::Sheep);
                    assert_eq!(*animal_amount, 1);
                    Some(*space)
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            rows,
            vec![Space::Forest, Space::Copse, Space::Grove],
            "spec conditions worker_space_used [forest, copse, grove]"
        );
        // The 2016 Consul Dirigens eligibility rule makes A164 a 4-player
        // card, so the 2/3-player projections drop it.
        assert!(crate::cards::card_set_for_game(2, true)
            .definition("A164")
            .is_none());
        assert!(crate::cards::card_set_for_game(3, true)
            .definition("A164")
            .is_none());
        assert!(crate::cards::card_set_for_game(4, true)
            .definition("A164")
            .is_some());
    }

    #[test]
    fn a164_exchanged_wood_stays_on_the_space_and_yields_one_sheep() {
        use crate::engine::{Action, Detail};
        use crate::pending::PendingResolution;

        let mut game = four_player_band_a_game("A164");
        game.public.players[0].supply.set(Good::Wood, 1);
        let wood_before = game.public.players[0].supply.get(Good::Wood);
        let sheep_before = game.public.players[0].animal_count(Animal::Sheep);

        let transition = game
            .apply_with_plans(
                Action {
                    space: Space::Forest,
                    detail: Detail::None,
                },
                None,
                None,
                &crate::harvest::SimpleHarvestDetails,
            )
            .expect("Forest use with an affordable A164 owner must pause");
        assert!(
            matches!(transition, crate::pending::Transition::Paused(_)),
            "expected the A164 decision, got: {transition:?}"
        );
        let decision = game.pending.clone().expect("the pause is recorded");
        match &decision.kind {
            crate::pending::PendingKind::Custom {
                source_card,
                payload,
            } => {
                assert_eq!(source_card, "A164");
                assert_eq!(
                    payload.get("type").and_then(|v| v.as_str()),
                    Some("after_worker_optional_animal_exchange")
                );
                assert_eq!(
                    payload.get("space_return_amount").and_then(|v| v.as_u64()),
                    Some(1),
                    "the exchanged wood stays on the accumulation space"
                );
            }
            other => panic!("unexpected pending kind: {other:?}"),
        }
        // The core action already took the Forest pile, so the owner holds
        // the taken wood plus the setup wood.
        let wood_at_pause = game.public.players[0].supply.get(Good::Wood);
        assert!(wood_at_pause > wood_before, "Forest paid out its pile");
        let forest_acc_at_pause = game
            .public
            .accumulations
            .get(&Space::Forest)
            .copied()
            .unwrap_or(0);

        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": true }),
        })
        .expect("confirming the exchange succeeds");
        assert_eq!(
            game.public.players[0].supply.get(Good::Wood),
            wood_at_pause - 1,
            "one wood is paid"
        );
        assert_eq!(
            game.public.players[0].animal_count(Animal::Sheep),
            sheep_before + 1,
            "one sheep is gained (the derived plan places it, pet slot when no enclosure exists)"
        );
        assert_eq!(
            game.public.accumulations.get(&Space::Forest).copied(),
            Some(forest_acc_at_pause + 1),
            "the exchanged wood stays on the accumulation space"
        );
    }

    #[test]
    fn a164_decline_pays_nothing_and_a_non_owner_use_does_not_pause() {
        use crate::engine::{Action, Detail};
        use crate::pending::{PendingResolution, Transition};

        // Declined: nothing is paid, gained or returned.
        let mut game = four_player_band_a_game("A164");
        game.public.players[0].supply.set(Good::Wood, 1);
        let transition = game
            .apply_with_plans(
                Action {
                    space: Space::Forest,
                    detail: Detail::None,
                },
                None,
                None,
                &crate::harvest::SimpleHarvestDetails,
            )
            .expect("affordable owner pauses");
        assert!(matches!(transition, Transition::Paused(_)));
        let wood_at_pause = game.public.players[0].supply.get(Good::Wood);
        let sheep_at_pause = game.public.players[0].animal_count(Animal::Sheep);
        let forest_acc_at_pause = game
            .public
            .accumulations
            .get(&Space::Forest)
            .copied()
            .unwrap_or(0);
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": false }),
        })
        .expect("declining succeeds");
        assert_eq!(game.public.players[0].supply.get(Good::Wood), wood_at_pause);
        assert_eq!(
            game.public.players[0].animal_count(Animal::Sheep),
            sheep_at_pause
        );
        assert_eq!(
            game.public
                .accumulations
                .get(&Space::Forest)
                .copied()
                .unwrap_or(0),
            forest_acc_at_pause,
            "a decline returns no wood to the space"
        );

        // Another player using a wood accumulation space never offers the
        // owner's exchange; the owner's own Grove use does (second row).
        let mut game = four_player_band_a_game("A164");
        game.public.players[0].supply.set(Good::Wood, 1);
        game.public.players[1].supply.set(Good::Wood, 1);
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("seat 0 first worker takes no wood space");
        assert!(
            game.pending.is_none(),
            "a non-wood space must not offer the exchange"
        );
        let seat1_wood_before = game.public.players[1].supply.get(Good::Wood);
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("seat 1 uses Forest");
        assert!(
            game.pending.is_none(),
            "another player's wood use must not offer the owner's exchange"
        );
        assert_eq!(
            game.public.players[1].supply.get(Good::Wood),
            seat1_wood_before + 3,
            "seat 1 simply takes the Forest pile"
        );
        // Turn rotation: seats 2 and 3 place their first workers before seat
        // 0's second worker is up again. (One placement advances the active
        // seat by one, so exactly two filler placements leave the turn with
        // seat 0's second worker.)
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .expect("seat 2 filler");
        game.apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("seat 3 filler");
        let transition = game
            .apply_with_plans(
                Action {
                    space: Space::Grove,
                    detail: Detail::None,
                },
                None,
                None,
                &crate::harvest::SimpleHarvestDetails,
            )
            .expect("the owner's own Grove use pauses on the second row");
        assert!(matches!(transition, Transition::Paused(_)));
        let decision = game.pending.clone().expect("the pause is recorded");
        match &decision.kind {
            crate::pending::PendingKind::Custom {
                source_card,
                payload,
            } => {
                assert_eq!(source_card, "A164");
                assert_eq!(
                    payload.get("space").map(|v| v.to_string()),
                    Some("\"grove\"".to_string()),
                    "the Grove row fired"
                );
            }
            other => panic!("unexpected pending kind: {other:?}"),
        }
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": true }),
        })
        .expect("confirming the Grove exchange succeeds");
        assert_eq!(
            game.public.accumulations.get(&Space::Grove).copied(),
            Some(1),
            "the exchanged wood stays on the Grove pile"
        );
    }

    /// A064 大麦製粉機 (Barley Mill) spec parity (data/bga-card-specs/A064.json):
    /// minor improvement, cost 1 wood, 1 printed point, no prerequisites; the
    /// printed alternative 4 clay / 2 stone is paid on top of the base wood,
    /// and the single harvest effect grants 1 food per harvested grain field.
    #[test]
    fn a064_cost_points_and_effect_params_match_the_spec() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let card = set.definition("A064").expect("A064 in the band A pool");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 1);
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        assert!(
            !card
                .effects
                .iter()
                .any(|e| matches!(e, CardEffect::Prerequisite { .. })),
            "A064 prints no prerequisites"
        );
        assert_eq!(
            card.effects,
            vec![
                CardEffect::OnPlayPayAlternativeCost {
                    options: vec![vec![(Good::Clay, 4)], vec![(Good::Stone, 2)]],
                },
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::GrainFieldsGrowing,
                    good: Good::Food,
                    amount: 1,
                },
            ]
        );

        // Affordability gates: the base wood is always required, plus at least
        // one whole alternative (4 clay or 2 stone).
        let mut p = Player::new(0, 0);
        assert!(!can_play(&set, card, &p, 1, 0), "no wood at all");
        p.supply.wood = 1;
        assert!(
            !can_play(&set, card, &p, 1, 0),
            "wood alone pays neither alternative"
        );
        p.supply.stone = 2;
        assert!(can_play(&set, card, &p, 1, 0));
        p.supply.stone = 0;
        p.supply.clay = 4;
        assert!(can_play(&set, card, &p, 1, 0));
        p.supply.clay = 3;
        assert!(!can_play(&set, card, &p, 1, 0), "3 clay is not 4 clay");
    }

    /// The engine's explicit alternative-cost choice: option 0 (4 clay)
    /// validates and option 1 (2 stone) is rejected without the stone; the
    /// chosen option is paid without ever touching the base wood.
    #[test]
    fn a064_alternative_cost_choice_validates_and_pays_one_option() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let card = set.definition("A064").expect("A064 in the band A pool");
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        p.supply.clay = 4;
        validate_minor_choice(card, &p, 0).expect("4 clay covers option 0");
        assert!(
            validate_minor_choice(card, &p, 1).is_err(),
            "2 stone is not available for option 1"
        );
        p.supply.stone = 2;
        validate_minor_choice(card, &p, 1).expect("2 stone covers option 1");
        apply_minor_choice(&set.definitions, card, &mut p, 1).expect("pay the stone option");
        assert_eq!(p.supply.stone, 0);
        assert_eq!(p.supply.wood, 1, "the choice never touches the base wood");
        assert_eq!(p.supply.clay, 4);
    }

    /// A064 dispatcher contract (A064-normal / A064-zero in
    /// data/bga-card-tests/A064.json): two growing grain fields are both
    /// harvested this field phase -> exactly 2 food; no growing grain field ->
    /// nothing. Vegetable fields and grain in the supply never count, and the
    /// dispatcher grants only the card bonus (the fields' own yield happens in
    /// harvest_fields afterwards), so the card fires again every harvest.
    #[test]
    fn a064_food_per_harvested_grain_field_via_dispatcher() {
        use crate::card_events::dispatch_harvest_field;
        use std::collections::BTreeMap;

        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut cards = CardState::default();
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("A064".into());
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;

        // A064-normal: remaining 2 and remaining 1 are both harvested fields.
        players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        players[0].farm[3].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        players[0].farm[4].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        players[0].supply.grain = 3;
        dispatch_harvest_field(
            &set,
            0,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut BTreeMap::new(),
            4,
            &used_spaces,
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &card_use_limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            players[0].supply.food, 2,
            "two harvested grain fields -> exactly 2 food"
        );
        assert_eq!(
            players[0].supply.grain, 3,
            "the fields' own yield is not part of the dispatcher"
        );

        // A064-zero: no growing grain field -> nothing (every_harvest).
        players[0].farm[2].tile = Tile::Empty;
        players[0].farm[3].tile = Tile::Empty;
        dispatch_harvest_field(
            &set,
            0,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut BTreeMap::new(),
            4,
            &used_spaces,
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &card_use_limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            players[0].supply.food, 2,
            "a growing vegetable field pays nothing"
        );
    }

    /// The legacy `harvest_field_rewards` differential path keeps the same
    /// per-field equivalence for A064.
    #[test]
    fn a064_legacy_harvest_field_rewards_match_the_dispatcher() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("A064".into());
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 1, "one harvested grain field -> 1 food");
        p.farm[3].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 3, "a second field adds exactly 1 food");
        p.farm[2].tile = Tile::Empty;
        p.farm[3].tile = Tile::Empty;
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 3, "no growing grain field -> nothing");
    }
}

/// A084 穀物飼料 (Silage): minor improvement, cost 0, prerequisite 2 fields,
/// 0 points. At the end of each non-harvest round, the owner may pay 1 grain
/// (from supply or field) to breed exactly one eligible species.
/// Tests mirror the C084 test suite but with allow_field_grain = true.
#[cfg(test)]
mod a084_silage_tests {
    use super::super::*;
    use crate::engine::{Action, Detail};
    use crate::model::{pasture_border, Animal, Config, Crop, Game, Pasture, Space, Tile};
    use crate::registry::build_default_registry;

    fn a084_set() -> CardSet {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.extend(
            verified_band_a_cards()
                .into_iter()
                .filter(|c| c.id == "A084"),
        );
        set
    }

    fn game_with_a084() -> Game {
        let config = Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, a084_set()).expect("game setup");
        // Teleport A084 into player 0's played area.
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != "A084");
        }
        game.cards.undealt.retain(|id| id != "A084");
        game.public.players[0].played_cards.push("A084".to_owned());
        // Player 0 is the active player; player 1 has already placed all workers,
        // so player 0's next action ends round 1 (a non-harvest round).
        game.public.active_player = 0;
        game.public.workers_placed = game.public.work_quota.clone();
        game.public.workers_placed[0] = game.public.work_quota[0] - 1;
        game.public.players[0].supply.food = 10;
        game.public.players[1].supply.food = 10;
        game
    }

    fn add_pasture(
        game: &mut Game,
        player: usize,
        id: u8,
        cells: Vec<usize>,
        animal: Animal,
        qty: u32,
    ) {
        for &cell in &cells {
            game.public.players[player].farm[cell].tile = Tile::Pasture { id };
        }
        game.public.players[player]
            .fences
            .extend(pasture_border(&cells));
        game.public.players[player].pastures.push(Pasture {
            id,
            cells,
            animal: Some(animal),
            quantity: qty,
        });
    }

    fn place_day_laborer() -> Action {
        Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        }
    }

    #[test]
    fn a084_definition_matches_the_spec() {
        let set = a084_set();
        let card = set.definition("A084").expect("A084 must be in band a");
        assert_eq!(card.kind, crate::cards::CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![]);
        assert_eq!(card.points, 0);

        let registry = build_default_registry().expect("default registry builds");
        let registered = registry
            .get_by_external("A084")
            .expect("A084 must be reachable through the default registry");
        assert_eq!(registered.to_card_definition(), card.clone());

        // Eligible at 2, 3 and 4 players.
        for players in [2usize, 3, 4] {
            assert!(crate::cards::card_set_for_game(players, true)
                .definition("A084")
                .is_some());
        }
    }

    #[test]
    fn a084_requires_two_fields_to_play() {
        let set = a084_set();
        let card = set.definition("A084").unwrap();
        // 0 fields -> cannot play
        let player = crate::model::Player::new(0, 10);
        assert!(!can_play(&set, card, &player, 1, 0), "A084 needs 2 fields");
        // 1 field -> cannot play
        let mut player = crate::model::Player::new(0, 10);
        player.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        assert!(!can_play(&set, card, &player, 1, 0), "A084 needs 2 fields");
        // 2 fields -> can play
        let mut player = crate::model::Player::new(0, 10);
        player.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        player.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        assert!(
            can_play(&set, card, &player, 1, 0),
            "2 fields: A084 is playable"
        );
    }

    #[test]
    fn a084_breeds_one_grain_for_one_offspring_at_non_harvest_round_end() {
        let mut game = game_with_a084();
        add_pasture(&mut game, 0, 0, vec![12, 13], Animal::Sheep, 2);
        game.public.players[0].supply.grain = 1;

        game.apply(place_day_laborer()).expect("action applies");

        assert_eq!(game.public.round, 2, "round advanced past round 1");
        assert_eq!(
            game.public.players[0].animal_count(Animal::Sheep),
            3,
            "one offspring joins the flock at round end"
        );
        assert_eq!(game.public.players[0].supply.grain, 0, "1 grain paid");
    }

    #[test]
    fn a084_does_not_fire_in_harvest_rounds() {
        let mut game = game_with_a084();
        // Advance to round 4, the first harvest round. Round-start dispatches
        // fire along the way; A084 must not breed on any of them.
        while game.public.round < 4 {
            game.start_round().expect("round start succeeds");
        }
        game.public.active_player = 0;
        game.public.workers_placed = game.public.work_quota.clone();
        game.public.workers_placed[0] = game.public.work_quota[0] - 1;
        add_pasture(&mut game, 0, 0, vec![12, 13], Animal::Sheep, 2);
        game.public.players[0].supply.grain = 1;

        game.apply(place_day_laborer())
            .expect("harvest round applies");

        // The harvest's own breeding phase breeds the 2 sheep into 3; A084 must
        // not add a second offspring nor charge grain on top.
        assert_eq!(game.public.round, 5);
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 3);
        assert_eq!(game.public.players[0].supply.grain, 1, "A084 must not fire");
    }

    #[test]
    fn a084_does_nothing_without_grain() {
        let mut game = game_with_a084();
        add_pasture(&mut game, 0, 0, vec![12, 13], Animal::Sheep, 2);
        game.public.players[0].supply.grain = 0;

        game.apply(place_day_laborer()).expect("action applies");

        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 2);
        assert_eq!(game.public.players[0].supply.grain, 0);
    }

    #[test]
    fn a084_can_pay_from_a_field() {
        let mut game = game_with_a084();
        add_pasture(&mut game, 0, 0, vec![12, 13], Animal::Cattle, 2);
        game.public.players[0].supply.grain = 0;
        game.public.players[0].farm[3].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };

        game.apply(place_day_laborer()).expect("action applies");

        assert_eq!(
            game.public.players[0].animal_count(Animal::Cattle),
            3,
            "field grain pays for A084"
        );
        assert_eq!(
            game.public.players[0].farm[3].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            },
            "the field's grain is consumed"
        );
    }

    #[test]
    fn a084_breeds_cattle_when_sheep_have_no_room() {
        let mut game = game_with_a084();
        // One-cell sheep pasture at full capacity (2 sheep, capacity 2) ...
        add_pasture(&mut game, 0, 0, vec![12], Animal::Sheep, 2);
        // ... and a cattle pasture with room.
        add_pasture(&mut game, 0, 1, vec![13, 14], Animal::Cattle, 2);
        // The pet slot is occupied, so the sheep have nowhere to go and the
        // single eligible species is cattle.
        game.public.players[0].pet = Some(Animal::Boar);
        game.public.players[0].supply.grain = 1;

        game.apply(place_day_laborer()).expect("action applies");

        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 2);
        assert_eq!(game.public.players[0].animal_count(Animal::Cattle), 3);
        assert_eq!(game.public.players[0].supply.grain, 0);
    }

    #[test]
    fn a084_does_nothing_without_room_for_anyone() {
        let mut game = game_with_a084();
        // One-cell sheep pasture at full capacity, no stables, no other species
        // with room, and the pet slot occupied: nothing can breed.
        add_pasture(&mut game, 0, 0, vec![12], Animal::Sheep, 2);
        game.public.players[0].pet = Some(Animal::Boar);
        game.public.players[0].supply.grain = 1;

        game.apply(place_day_laborer()).expect("action applies");

        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 2);
        assert_eq!(
            game.public.players[0].supply.grain, 1,
            "grain is not paid when nothing breeds"
        );
    }

    #[test]
    fn a084_bred_offspring_can_come_from_a_free_stable() {
        let mut game = game_with_a084();
        // Full one-cell sheep pasture; no second pasture; a free stable in the farm.
        add_pasture(&mut game, 0, 0, vec![12], Animal::Sheep, 2);
        game.public.players[0].farm[7].stable = true;
        assert!(game.public.players[0].farm[7].stable_animal.is_none());
        game.public.players[0].supply.grain = 1;

        game.apply(place_day_laborer()).expect("action applies");

        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 3);
        assert_eq!(
            game.public.players[0].farm[7].stable_animal,
            Some(Animal::Sheep)
        );
        assert_eq!(game.public.players[0].supply.grain, 0);
    }

    #[test]
    fn a084_fires_again_at_the_next_non_harvest_round_end() {
        let mut game = game_with_a084();
        add_pasture(&mut game, 0, 0, vec![12, 13], Animal::Sheep, 2);
        game.public.players[0].supply.grain = 2;

        game.apply(place_day_laborer()).expect("round 1 applies");
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 3);

        // Round 2 is also a non-harvest round; seat the players the same way.
        game.public.active_player = 0;
        game.public.workers_placed = game.public.work_quota.clone();
        game.public.workers_placed[0] = game.public.work_quota[0] - 1;
        game.apply(place_day_laborer()).expect("round 2 applies");

        assert_eq!(game.public.round, 3);
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 4);
        assert_eq!(game.public.players[0].supply.grain, 0);
    }

    fn a030_test_game(seed: u64) -> crate::model::Game {
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).expect("basic set");
        if set.definition("A030").is_none() {
            if let Some(a030) = verified_band_a_cards().into_iter().find(|c| c.id == "A030") {
                set.definitions.push(a030);
            }
        }
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|d| d.kind == CardKind::MinorImprovement && d.id != "A030")
            .map(|d| d.id.clone())
            .collect();
        let occupations: Vec<String> = set
            .definitions
            .iter()
            .filter(|d| d.kind == CardKind::Occupation)
            .map(|d| d.id.clone())
            .collect();
        let mut hands = vec![Vec::new(), Vec::new()];
        hands[0].extend(minors[0..7].iter().cloned());
        hands[1].extend(minors[7..14].iter().cloned());
        hands[0].extend(occupations[0..7].iter().cloned());
        hands[1].extend(occupations[7..14].iter().cloned());

        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("game setup");
        game.public.players[0].played_cards.push("A030".into());
        game.public.players[0]
            .improvements
            .push(Improvement::Fireplace2);
        game
    }

    #[test]
    fn a030_requires_no_grain_fields() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let card = set.definition("A030").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);

        let mut p = Player::new(0, 2);
        assert!(can_play(&set, card, &p, 1, 0));

        // Empty field and vegetable field do not block A030.
        p.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        assert!(can_play(&set, card, &p, 1, 0));

        // Any grain field blocks A030.
        p.farm[3].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        assert!(!can_play(&set, card, &p, 1, 0));

        let mut hand = vec!["A030".into()];
        let err = play(
            &set,
            &mut hand,
            &mut p,
            "A030",
            CardKind::MinorImprovement,
            0,
            1,
        );
        assert!(err.is_err(), "A030 must not be playable with a grain field");
    }

    #[test]
    fn a030_after_bake_bread_optional_exchange_confirm_and_decline() {
        use crate::engine::{Action, Detail};
        use crate::pending::{PendingKind, PendingResolution, Transition};

        let setup_game = || {
            let mut game = a030_test_game(0xA030);
            game.public.players[0].supply.grain = 2;
            game
        };

        // Confirm: 1 grain baked (2 food) + A030 exchanges 1 grain for 2 food and 1 bonus point.
        let mut game_confirm = setup_game();
        let tr = game_confirm
            .apply_with_plans(
                Action {
                    space: Space::GrainUtilization,
                    detail: Detail::Sow {
                        plantings: vec![],
                        bake: 1,
                    },
                },
                None,
                None,
                &crate::harvest::SimpleHarvestDetails,
            )
            .expect("bake bread should succeed");
        assert!(matches!(tr, Transition::Paused(_)));
        let pending = game_confirm.pending().expect("A030 pending decision");
        assert!(matches!(
            &pending.kind,
            PendingKind::AfterBakeBreadOptionalExchange { source_card, .. } if source_card == "A030"
        ));
        let outcome = game_confirm
            .resolve_pending_and_resume(PendingResolution::AfterBakeBreadOptionalExchange {
                confirmed: true,
            })
            .expect("confirm resolution");
        assert_eq!(outcome, Transition::Completed);
        assert_eq!(game_confirm.public.players[0].supply.grain, 0);
        assert_eq!(game_confirm.public.players[0].supply.food, 6);
        assert_eq!(game_confirm.public.players[0].bonus_points, 1);

        // Decline: keeps the remaining 1 grain, no extra food or bonus point.
        let mut game_decline = setup_game();
        let tr = game_decline
            .apply_with_plans(
                Action {
                    space: Space::GrainUtilization,
                    detail: Detail::Sow {
                        plantings: vec![],
                        bake: 1,
                    },
                },
                None,
                None,
                &crate::harvest::SimpleHarvestDetails,
            )
            .expect("bake bread should succeed");
        assert!(matches!(tr, Transition::Paused(_)));
        let outcome = game_decline
            .resolve_pending_and_resume(PendingResolution::AfterBakeBreadOptionalExchange {
                confirmed: false,
            })
            .expect("decline resolution");
        assert_eq!(outcome, Transition::Completed);
        assert_eq!(game_decline.public.players[0].supply.grain, 1);
        assert_eq!(game_decline.public.players[0].supply.food, 4);
        assert_eq!(game_decline.public.players[0].bonus_points, 0);
    }

    #[test]
    fn a030_not_triggered_when_no_grain_left_after_bake() {
        use crate::engine::{Action, Detail};
        use crate::pending::Transition;

        // Use seed 0xA030 so GrainUtilization is revealed in round 1.
        let mut game = a030_test_game(0xA030);
        game.public.players[0].supply.grain = 1;

        let tr = game
            .apply_with_plans(
                Action {
                    space: Space::GrainUtilization,
                    detail: Detail::Sow {
                        plantings: vec![],
                        bake: 1,
                    },
                },
                None,
                None,
                &crate::harvest::SimpleHarvestDetails,
            )
            .expect("bake bread should succeed");
        assert_eq!(tr, Transition::Completed);
        assert_eq!(game.public.players[0].supply.grain, 0);
        assert_eq!(game.public.players[0].supply.food, 4);
        assert_eq!(game.public.players[0].bonus_points, 0);
    }
}

/// A137 川辺の羊飼い (Riverside Shepherd): whenever the owner uses the Sheep
/// Market or the Reed Bank, they may take 1 item from the OTHER space (1 reed
/// from the Reed Bank / 1 sheep from the Sheep Market). The specification
/// records `optional: true` / `decision_owner: owner`
/// (data/bga-card-specs/A137.json), so every offered take is the owner's
/// choice: confirming moves exactly one item, declining moves nothing, and an
/// empty other space offers no decision at all.
#[cfg(test)]
mod a137_riverside_shepherd_tests {
    use crate::card_events::dispatch_after_worker;
    use crate::cards::{
        card_set_for_game, verified_band_a_cards, CardEffect, CardKind, CardRequirement, CardSet,
        CardState,
    };
    use crate::engine::{Action, AnimalPlan, Detail};
    use crate::model::{Animal, Config, Game, Good, Player, RoundCard, Space};
    use crate::pending::{PendingDecision, PendingResolution};
    use std::collections::{BTreeMap, BTreeSet};

    fn a137_only_set() -> CardSet {
        CardSet {
            definitions: verified_band_a_cards()
                .into_iter()
                .filter(|card| card.id == "A137")
                .collect(),
        }
    }

    #[test]
    fn a137_definition_matches_the_spec() {
        let cards = verified_band_a_cards();
        let card = cards
            .iter()
            .find(|card| card.id == "A137")
            .expect("A137 is defined in band A");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty(), "A137 has no play cost");
        assert_eq!(card.points, 0, "A137 has no printed points");
        assert_eq!(
            card.effects.len(),
            2,
            "A137 has the eligibility prerequisite plus the paired-space effect"
        );
        assert!(matches!(
            card.effects.first(),
            Some(CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3)
            })
        ));
        let take = card.effects.iter().find_map(|effect| match effect {
            CardEffect::AfterWorkerOptionalTakeOtherAccumulation {
                sheep_market,
                reed_bank,
            } => Some((*sheep_market, *reed_bank)),
            _ => None,
        });
        assert_eq!(
            take,
            Some((Space::SheepMarket, Space::ReedBank)),
            "A137 pairs Sheep Market with Reed Bank"
        );
    }

    #[test]
    fn a137_pool_eligibility_is_two_no_three_and_four_yes() {
        assert!(card_set_for_game(2, true).definition("A137").is_none());
        assert!(card_set_for_game(3, true).definition("A137").is_some());
        assert!(card_set_for_game(4, true).definition("A137").is_some());
    }

    /// Drive the after-worker dispatcher directly and return the offered
    /// decision (if any) without resolving it.
    fn dispatch_offer(
        space: Space,
        reed_bank_reed: u32,
        sheep_market_sheep: u32,
    ) -> Option<PendingDecision> {
        let set = a137_only_set();
        let mut cards = CardState::default();
        let mut players = vec![Player::new(0, 0), Player::new(1, 0), Player::new(2, 0)];
        players[0].played_cards.push("A137".to_string());
        let mut improvement_market = vec![];
        let mut delayed_well = BTreeMap::new();
        let used_spaces = BTreeSet::new();
        let mut accumulations: BTreeMap<Space, u32> = BTreeMap::new();
        if reed_bank_reed > 0 {
            accumulations.insert(Space::ReedBank, reed_bank_reed);
        }
        let mut animal_accumulations: BTreeMap<Space, u32> = BTreeMap::new();
        if sheep_market_sheep > 0 {
            animal_accumulations.insert(Space::SheepMarket, sheep_market_sheep);
        }
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let mut card_uses_game = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        let mut well_mirror = BTreeMap::new();
        dispatch_after_worker(
            &set,
            0,
            space,
            None,
            &mut cards,
            &mut players,
            &mut improvement_market,
            &mut delayed_well,
            1,
            0,
            &used_spaces,
            &mut accumulations,
            &animal_accumulations,
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            true,
            &mut well_mirror,
        )
        .expect("after-worker dispatch succeeds");
        pending
    }

    #[test]
    fn a137_offers_only_the_paired_direction_when_the_other_space_holds_an_item() {
        // Sheep Market use reads the Reed Bank (goods accumulation).
        let reed_offer = dispatch_offer(Space::SheepMarket, 2, 0)
            .expect("Sheep Market use with reed on the Reed Bank offers a take");
        assert_eq!(
            reed_offer.context.get("type").and_then(|v| v.as_str()),
            Some("after_worker_optional_take_other_accumulation")
        );
        assert_eq!(
            reed_offer
                .context
                .get("animal_side")
                .and_then(|v| v.as_bool()),
            Some(false)
        );

        // Reed Bank use reads the Sheep Market (animal-market ledger).
        let sheep_offer = dispatch_offer(Space::ReedBank, 0, 1)
            .expect("Reed Bank use with a sheep on the Sheep Market offers a take");
        assert_eq!(
            sheep_offer
                .context
                .get("animal_side")
                .and_then(|v| v.as_bool()),
            Some(true)
        );

        // "1 item (if possible)": an empty other space offers nothing.
        assert!(dispatch_offer(Space::SheepMarket, 0, 5).is_none());
        assert!(dispatch_offer(Space::ReedBank, 5, 0).is_none());

        // Any other action space never triggers A137.
        assert!(dispatch_offer(Space::Forest, 2, 2).is_none());
    }

    fn hands_with_a137(set: &CardSet, players: usize) -> Vec<Vec<String>> {
        let mut occupations: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation && card.id != "A137")
            .map(|card| card.id.clone())
            .collect();
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement)
            .map(|card| card.id.clone())
            .collect();
        occupations.insert(0, "A137".to_string());
        assert!(
            occupations.len() >= 7 * players,
            "pool needs 7 occupations per seat"
        );
        assert!(
            minors.len() >= 7 * players,
            "pool needs 7 minor improvements per seat"
        );
        let mut hands = vec![Vec::new(); players];
        let mut occ_cursor = 0;
        let mut minor_cursor = 0;
        for hand in &mut hands {
            hand.extend_from_slice(&occupations[occ_cursor..occ_cursor + 7]);
            occ_cursor += 7;
        }
        for hand in &mut hands {
            hand.extend_from_slice(&minors[minor_cursor..minor_cursor + 7]);
            minor_cursor += 7;
        }
        hands
    }

    fn a137_game(players: usize) -> Game {
        let set = card_set_for_game(players, true);
        assert!(
            set.definition("A137").is_some(),
            "A137 must be in the {players}-player pool"
        );
        let hands = hands_with_a137(&set, players);
        let config = Config {
            players,
            seed: 0xA137,
            additional_action_space_enabled: false,
        };
        Game::with_cards_and_hands_with_start_player(config, set, hands, 0)
            .expect("valid explicit A137 game")
    }

    fn play_a137(game: &mut Game) {
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "A137".into(),
            },
        })
        .expect("playing A137 via Lessons succeeds");
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "A137"));
    }

    fn reveal_sheep_market(game: &mut Game, standing: u32) {
        if !game.public.revealed.contains(&RoundCard::SheepMarket) {
            game.public.revealed.push(RoundCard::SheepMarket);
        }
        game.public
            .animal_accumulations
            .insert(Space::SheepMarket, standing);
    }

    /// The other two seats place one worker each so seat 0 acts again in
    /// round 1 (every seat starts with two family members).
    fn pass_other_seats(game: &mut Game) {
        for space in [Space::Forest, Space::Grove] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap_or_else(|e| panic!("pass seat action {space:?} fails: {e}"));
        }
    }

    fn apply_worker(game: &mut Game, space: Space, detail: Detail) {
        game.apply_with_plans(
            Action { space, detail },
            None,
            None,
            &crate::harvest::SimpleHarvestDetails,
        )
        .unwrap_or_else(|e| panic!("action {space:?} must succeed: {e}"));
    }

    #[test]
    fn a137_sheep_market_use_takes_one_reed_when_confirmed() {
        let mut game = a137_game(3);
        play_a137(&mut game);
        pass_other_seats(&mut game);
        reveal_sheep_market(&mut game, 1);
        game.public.accumulations.insert(Space::ReedBank, 2);

        apply_worker(
            &mut game,
            Space::SheepMarket,
            Detail::Animals(AnimalPlan {
                animal: Animal::Sheep,
                to_pastures: vec![],
                to_stables: vec![],
                pet: true,
                cook: 0,
                discard: 0,
                to_cards: vec![],
            }),
        );

        let pending = game
            .pending
            .clone()
            .expect("Sheep Market use offers the optional reed take");
        assert_eq!(
            pending.context.get("type").and_then(|v| v.as_str()),
            Some("after_worker_optional_take_other_accumulation")
        );
        assert_eq!(
            game.public.players[0].supply.get(Good::Reed),
            0,
            "nothing moves before the owner answers"
        );
        assert_eq!(
            game.public.accumulations.get(&Space::ReedBank).copied(),
            Some(2)
        );

        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": true }),
        })
        .expect("confirming the A137 reed take resolves");

        assert_eq!(game.public.players[0].supply.get(Good::Reed), 1);
        assert_eq!(
            game.public.accumulations.get(&Space::ReedBank).copied(),
            Some(1),
            "exactly one reed leaves the Reed Bank"
        );
        assert!(game.pending.is_none());
    }

    #[test]
    fn a137_decline_moves_nothing() {
        let mut game = a137_game(3);
        play_a137(&mut game);
        pass_other_seats(&mut game);
        reveal_sheep_market(&mut game, 1);
        game.public.accumulations.insert(Space::ReedBank, 2);

        apply_worker(
            &mut game,
            Space::SheepMarket,
            Detail::Animals(AnimalPlan {
                animal: Animal::Sheep,
                to_pastures: vec![],
                to_stables: vec![],
                pet: true,
                cook: 0,
                discard: 0,
                to_cards: vec![],
            }),
        );
        assert!(game.pending.is_some());

        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": false }),
        })
        .expect("declining the A137 reed take resolves");

        assert_eq!(game.public.players[0].supply.get(Good::Reed), 0);
        assert_eq!(
            game.public.accumulations.get(&Space::ReedBank).copied(),
            Some(2),
            "the Reed Bank is untouched on a decline"
        );
        assert!(game.pending.is_none());
    }

    #[test]
    fn a137_empty_reed_bank_offers_no_decision() {
        let mut game = a137_game(3);
        play_a137(&mut game);
        pass_other_seats(&mut game);
        reveal_sheep_market(&mut game, 1);
        let _ = game.public.accumulations.remove(&Space::ReedBank);

        apply_worker(
            &mut game,
            Space::SheepMarket,
            Detail::Animals(AnimalPlan {
                animal: Animal::Sheep,
                to_pastures: vec![],
                to_stables: vec![],
                pet: true,
                cook: 0,
                discard: 0,
                to_cards: vec![],
            }),
        );

        assert!(
            game.pending.is_none(),
            "an empty Reed Bank offers no A137 decision"
        );
        assert_eq!(game.public.players[0].supply.get(Good::Reed), 0);
    }

    #[test]
    fn a137_reed_bank_use_takes_one_sheep_from_the_sheep_market() {
        let mut game = a137_game(3);
        play_a137(&mut game);
        pass_other_seats(&mut game);
        reveal_sheep_market(&mut game, 2);
        game.public.accumulations.insert(Space::ReedBank, 1);

        let sheep_before = game.public.players[0].animal_count(Animal::Sheep);
        apply_worker(&mut game, Space::ReedBank, Detail::None);

        let pending = game
            .pending
            .clone()
            .expect("Reed Bank use offers the optional sheep take");
        assert_eq!(
            pending.context.get("type").and_then(|v| v.as_str()),
            Some("after_worker_optional_take_other_accumulation")
        );
        assert_eq!(
            pending.context.get("animal_side").and_then(|v| v.as_bool()),
            Some(true)
        );
        assert_eq!(
            game.public.players[0].animal_count(Animal::Sheep),
            sheep_before,
            "the sheep has not moved before the owner answers"
        );

        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": true }),
        })
        .expect("confirming the A137 sheep take resolves");

        assert_eq!(
            game.public.players[0].animal_count(Animal::Sheep),
            sheep_before + 1,
            "the taken sheep is placed on the owner's farm"
        );
        assert_eq!(
            game.public
                .animal_accumulations
                .get(&Space::SheepMarket)
                .copied(),
            Some(1),
            "exactly one sheep leaves the Sheep Market"
        );
        assert!(game.pending.is_none());
    }
}

#[cfg(test)]
mod a126_master_workman_tests {
    use super::verified_band_a_cards;
    use crate::cards::{CardEffect, CardKind, CardSet};
    use crate::engine::{Action, AnimalPlan, Detail};
    use crate::model::{Animal, Config, Game, Good, RoundCard, Space, Tile};

    /// Two-player game with A126 already in seat 0's played area. The plain
    /// occupation play path is shared engine code; these tests pin the effect.
    fn game_with_a126_in_play() -> Game {
        let mut set = crate::cards::verified_basic_card_set(2).expect("basic set");
        if set.definition("A126").is_none() {
            if let Some(a126) = verified_band_a_cards().into_iter().find(|c| c.id == "A126") {
                set.definitions.push(a126);
            }
        }
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|d| d.kind == CardKind::MinorImprovement && d.id != "A126")
            .map(|d| d.id.clone())
            .collect();
        let occupations: Vec<String> = set
            .definitions
            .iter()
            .filter(|d| d.kind == CardKind::Occupation)
            .map(|d| d.id.clone())
            .collect();
        let mut hands = vec![Vec::new(), Vec::new()];
        hands[0].extend(minors[0..7].iter().cloned());
        hands[1].extend(minors[7..14].iter().cloned());
        hands[0].extend(occupations[0..7].iter().cloned());
        hands[1].extend(occupations[7..14].iter().cloned());
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 0xA126,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("game setup");
        game.public.players[0].played_cards.push("A126".into());
        game
    }

    #[test]
    fn a126_definition_is_a_free_occupation_with_four_slot_rows() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let card = set.definition("A126").expect("A126 defined");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        let rows: Vec<(u8, Good)> = card
            .effects
            .iter()
            .filter_map(|effect| match effect {
                CardEffect::BeforeWorkerGainIfRevealedInRounds {
                    rounds,
                    good,
                    amount,
                } => {
                    assert_eq!(*amount, 1);
                    assert_eq!(rounds.len(), 1);
                    Some((rounds[0], *good))
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            rows,
            vec![
                (1, Good::Wood),
                (2, Good::Clay),
                (3, Good::Reed),
                (4, Good::Stone)
            ]
        );
    }

    /// The printed "round N action space card" is the card sitting in the Nth
    /// reveal slot (2016 stage 1 reveals exactly one card per round in rounds
    /// 1-4), and each slot carries its own resource: wood/clay/reed/stone.
    #[test]
    fn a126_gain_follows_the_revealed_round_slot() {
        let defs = verified_band_a_cards();
        let mut game = game_with_a126_in_play();
        game.public.revealed = vec![
            RoundCard::Fencing,
            RoundCard::MajorImprovement,
            RoundCard::SheepMarket,
            RoundCard::GrainUtilization,
        ];
        let owner = &game.public.players[0];
        assert_eq!(
            crate::engine::workman_placement_gain(&defs, owner, &game.public, Space::Fencing),
            Some((Good::Wood, 1))
        );
        assert_eq!(
            crate::engine::workman_placement_gain(
                &defs,
                owner,
                &game.public,
                Space::MajorImprovement
            ),
            Some((Good::Clay, 1))
        );
        assert_eq!(
            crate::engine::workman_placement_gain(&defs, owner, &game.public, Space::SheepMarket),
            Some((Good::Reed, 1))
        );
        assert_eq!(
            crate::engine::workman_placement_gain(
                &defs,
                owner,
                &game.public,
                Space::GrainUtilization
            ),
            Some((Good::Stone, 1))
        );
        // Slot 5 is beyond the printed rounds 1-4 even though it is a round
        // card, and fixed board spaces never match.
        game.public.revealed.push(RoundCard::FamilyGrowthWithRoom);
        assert_eq!(
            crate::engine::workman_placement_gain(
                &defs,
                owner,
                &game.public,
                Space::FamilyGrowthWithRoom
            ),
            None
        );
        assert_eq!(
            crate::engine::workman_placement_gain(&defs, owner, &game.public, Space::DayLaborer),
            None
        );
        // The gain is the card owner's: another seat's placement gains nothing.
        let outsider = &game.public.players[1];
        assert_eq!(
            crate::engine::workman_placement_gain(&defs, outsider, &game.public, Space::Fencing),
            None
        );
    }

    /// The gain lands BEFORE the action executes, so it may pay for the action
    /// itself: three wood plus A126's round-1 wood complete a four-edge
    /// single-cell pasture that three wood alone could not pay for.
    #[test]
    fn a126_round1_card_grants_wood_before_the_action_pays() {
        let mut game = game_with_a126_in_play();
        game.public.revealed = vec![RoundCard::Fencing];
        game.public.players[0].supply.wood = 3;
        let stone = game.public.players[0].supply.stone;
        game.apply(Action {
            space: Space::Fencing,
            detail: Detail::Fence {
                pastures: vec![vec![4]],
            },
        })
        .expect("the pre-placement wood must complete the fence payment");
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.wood, 0);
        assert_eq!(owner.supply.stone, stone, "round-1 row grants wood only");
        assert!(matches!(owner.farm[4].tile, Tile::Pasture { .. }));
    }

    /// Contract A126-round4 (data/bga-card-tests/A126.json): using the round-4
    /// card grants stone_delta 1 and the other slot rows stay silent.
    #[test]
    fn a126_round4_card_grants_stone_before_the_action() {
        let mut game = game_with_a126_in_play();
        game.public.revealed = vec![
            RoundCard::MajorImprovement,
            RoundCard::Fencing,
            RoundCard::GrainUtilization,
            RoundCard::SheepMarket,
        ];
        let (wood, clay, reed, stone) = {
            let supply = &game.public.players[0].supply;
            (supply.wood, supply.clay, supply.reed, supply.stone)
        };
        // Take whatever sheep the market holds (possibly none) as the pet.
        let accumulations = &game.public.animal_accumulations;
        let sheep = accumulations.get(&Space::SheepMarket).copied().unwrap_or(0);
        let plan = if sheep > 0 {
            AnimalPlan {
                animal: Animal::Sheep,
                pet: true,
                discard: sheep - 1,
                cook: 0,
                to_cards: vec![],
                to_pastures: vec![],
                to_stables: vec![],
            }
        } else {
            AnimalPlan::discard_all(Animal::Sheep, 0)
        };
        game.apply(Action {
            space: Space::SheepMarket,
            detail: Detail::Animals(plan),
        })
        .expect("sheep market take succeeds");
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.stone, stone + 1, "round-4 slot grants stone");
        assert_eq!(owner.supply.wood, wood, "round-4 slot grants no wood");
        assert_eq!(owner.supply.clay, clay, "round-4 slot grants no clay");
        assert_eq!(owner.supply.reed, reed, "round-4 slot grants no reed");
        assert_eq!(owner.animal_count(Animal::Sheep), sheep.min(1));
    }

    /// Non-round-card spaces never trigger, and the gain stays with the card
    /// owner: the other seat's use of a round card grants seat 0 nothing.
    #[test]
    fn a126_not_triggered_by_other_spaces_or_other_players() {
        let mut game = game_with_a126_in_play();
        game.public.revealed = vec![
            RoundCard::MajorImprovement,
            RoundCard::Fencing,
            RoundCard::GrainUtilization,
            RoundCard::SheepMarket,
        ];
        let (wood, clay, reed, stone) = {
            let supply = &game.public.players[0].supply;
            (supply.wood, supply.clay, supply.reed, supply.stone)
        };
        // Contract A126-not-triggered: a non-round action space grants nothing
        // (day laborer's default gain is food, not a building material).
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("day laborer succeeds");
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.wood, wood);
        assert_eq!(owner.supply.clay, clay);
        assert_eq!(owner.supply.reed, reed);
        assert_eq!(owner.supply.stone, stone);
        // Seat 1 (no A126) uses the round-4 card: nobody gains.
        let accumulations = &game.public.animal_accumulations;
        let sheep = accumulations.get(&Space::SheepMarket).copied().unwrap_or(0);
        let plan = if sheep > 0 {
            AnimalPlan {
                animal: Animal::Sheep,
                pet: true,
                discard: sheep - 1,
                cook: 0,
                to_cards: vec![],
                to_pastures: vec![],
                to_stables: vec![],
            }
        } else {
            AnimalPlan::discard_all(Animal::Sheep, 0)
        };
        game.apply(Action {
            space: Space::SheepMarket,
            detail: Detail::Animals(plan),
        })
        .expect("opponent sheep market take succeeds");
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.wood, wood);
        assert_eq!(owner.supply.clay, clay);
        assert_eq!(owner.supply.reed, reed);
        assert_eq!(owner.supply.stone, stone);
        let rival = &game.public.players[1];
        assert_eq!(rival.supply.stone, 0, "seat 1 has no A126");
    }
}

/// A091 焼畑農家 (Shifting Cultivator) decline / no-site / non-trigger lib
/// tests, rebuilt from PR #1805. The definition shape, the paid accept path
/// and the unaffordable boundary are already proven by
/// `a091_definition_is_paid_extra_plow_on_wood_spaces` and
/// `a091_plows_extra_on_forest_for_3_food_and_not_without_food` (the PR's
/// duplicates of those were dropped during the rebuild), so only the cases
/// main lacks are kept here: the shared optional paid-plow route
/// (CardEffect::PlowField + AfterWorkerSpaces + PendingKind::PlowFields)
/// exercised through the engine's after-worker dispatch and the typed
/// pending resolution (decline / no legal site / other spaces).
#[cfg(test)]
mod a091_shifting_cultivator_tests {
    use super::super::*;
    use crate::card_events::dispatch_after_worker_with_previous;
    use crate::model::{Config, Game};
    use crate::pending::{PendingDecision, PendingResolution};
    use std::collections::BTreeMap;

    fn a091_dispatch(
        space: Space,
        owner_food: u32,
        prepare: impl FnOnce(&mut Player),
    ) -> (Player, Option<PendingDecision>) {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut players = vec![Player::new(0, owner_food)];
        prepare(&mut players[0]);
        players[0].played_cards.push("A091".to_owned());
        let mut cards = crate::cards::CardState::default();
        let mut market = Vec::new();
        let mut well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let used = std::collections::BTreeSet::new();
        let mut accumulations: BTreeMap<Space, u32> = BTreeMap::new();
        let animal_accumulations: BTreeMap<Space, u32> = BTreeMap::new();
        let mut budget = 64u32;
        let mut uses: BTreeMap<String, u32> = BTreeMap::new();
        let mut uses_game: BTreeMap<String, u32> = BTreeMap::new();
        let limits: BTreeMap<String, u32> = BTreeMap::new();
        let mut pending = None;
        let mut well_schedule: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        dispatch_after_worker_with_previous(
            &set,
            0,
            space,
            None,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            1,
            0,
            &used,
            &mut accumulations,
            &animal_accumulations,
            &mut budget,
            &mut uses,
            &mut uses_game,
            &limits,
            &mut pending,
            false,
            &mut well_schedule,
            None,
            None,
            None,
            0,
            vec![],
        )
        .expect("after-worker dispatch resolves");
        (players.remove(0), pending)
    }

    /// Resolves `decision` on a fresh two-player game whose player 0 owns the
    /// card, with the state hash stamped so the typed resolution accepts it.
    fn resolve_on_game(
        p: Player,
        mut decision: PendingDecision,
        resolution: PendingResolution,
    ) -> Player {
        let mut game = Game::new(Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        });
        game.public.players[0] = p;
        decision.state_hash_before = game.state_hash();
        game.pending = Some(decision);
        game.resolve_pending(resolution)
            .expect("the typed resolution applies");
        game.public.players.remove(0)
    }

    /// Declining the offered paid plow changes nothing: no field, no payment.
    #[test]
    fn a091_decline_pays_nothing_and_plows_nothing() {
        let (p, pending) = a091_dispatch(Space::Forest, 5, |_| {});
        let decision = pending.expect("A091 offers the paid plow on Forest");
        let fields_before = p.fields();
        let owner = resolve_on_game(
            p,
            decision,
            PendingResolution::PlowFields {
                site_indices: vec![],
            },
        );
        assert_eq!(owner.fields(), fields_before, "no extra field");
        assert_eq!(owner.supply.food, 5, "nothing paid on decline");
    }

    /// A farm without a legal plow site offers nothing even when affordable.
    #[test]
    fn a091_without_a_legal_field_site_no_offer() {
        let (p, pending) = a091_dispatch(Space::Forest, 5, |player| {
            for cell in player.farm.iter_mut() {
                cell.tile = Tile::Room;
            }
        });
        assert!(pending.is_none(), "no legal plow site means no offer");
        assert_eq!(p.supply.food, 5);
        assert_eq!(p.fields(), 0);
    }

    /// Non-wood spaces never trigger the card.
    #[test]
    fn a091_not_triggered_by_other_spaces() {
        for space in [Space::ClayPit, Space::DayLaborer, Space::Fishing] {
            let (p, pending) = a091_dispatch(space, 5, |_| {});
            assert!(pending.is_none(), "{space:?} must not offer the A091 plow");
            assert_eq!(p.supply.food, 5, "{space:?} must not charge food");
            assert_eq!(p.fields(), 0, "{space:?} must not plow");
        }
    }
}

/// A136 監督官 (Drudgery Reeve): on-play unstarted-rounds wood tiers
/// (contract A136-normal) and the all-player building-resource threshold
/// bonus (contract A136-score), from `data/bga-card-specs/A136.json`.
#[cfg(test)]
mod a136_drudgery_reeve_tests {
    use super::super::*;
    use crate::card_events::dispatch_play;
    use std::collections::{BTreeMap, BTreeSet};

    fn a136_card() -> CardDefinition {
        verified_band_a_cards()
            .into_iter()
            .find(|card| card.id == "A136")
            .expect("A136 must be defined in verified_band_a_cards")
    }

    #[test]
    fn a136_definition_matches_the_printed_text() {
        let card = a136_card();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty(), "A136 has no play cost");
        assert_eq!(card.points, 0, "A136 has no printed points");
        // 3+ players only (ledger `eligible_2=no`, printed 3+ prerequisite).
        assert!(matches!(
            card.effects.first(),
            Some(CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3)
            })
        ));
        // On play: 3/6/9 unstarted rounds -> 2/3/4 wood (cumulative tiers).
        assert!(
            card.effects.iter().any(|effect| matches!(
                effect,
                CardEffect::OnPlayGainByRemainingRounds {
                    good: Good::Wood,
                    rows
                } if *rows == vec![(3, 2), (6, 3), (9, 4)]
            )),
            "A136 carries the unstarted-rounds wood tier table"
        );
        // At scoring: each player with 1+/2+/3+ of every building resource
        // gets 1/3/5 bonus points (all players, single tier).
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::AllPlayerEndGameBonus {
                rule: AllPlayerScoreBonusRule::AllBuildingResourcesThresholds
            }
        )));
        // Band A stays out of the A/B two-player preset.
        let preset = verified_basic_card_set(2).expect("verified 2-player set");
        assert!(preset.definition("A136").is_none());
    }

    fn dispatch_a136_play(set: &CardSet, player: &mut Player, round: u8) {
        let mut cards = CardState {
            hands: vec![vec!["A136".to_owned()], vec![]],
            ..Default::default()
        };
        let mut players = vec![player.clone(), Player::new(1, 0)];
        // dispatch_play runs after the card enters the played area.
        players[0].played_cards.push("A136".to_owned());
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut budget = 64u32;
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut pending = None;
        dispatch_play(
            set,
            0,
            "A136",
            0,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            round,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            true,
        )
        .unwrap_or_else(|error| panic!("dispatch_play A136: {error}"));
        assert!(pending.is_none(), "A136 must not create a pending decision");
        *player = players[0].clone();
    }

    #[test]
    fn a136_on_play_grants_the_highest_unstarted_rounds_tier() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        // Contract A136-normal: remaining_rounds 9 (round 5) -> 4 wood.
        // Unstarted = 14 - round, cumulative "at least" tiers, nothing
        // below 3 remaining rounds; no other good moves.
        for (round, expected_wood) in [(1, 4), (5, 4), (8, 3), (11, 2), (12, 0), (14, 0)] {
            let mut player = Player::new(0, 0);
            dispatch_a136_play(&set, &mut player, round);
            assert_eq!(player.supply.wood, expected_wood, "round {round}");
            for good in [
                Good::Clay,
                Good::Reed,
                Good::Stone,
                Good::Food,
                Good::Grain,
                Good::Vegetable,
            ] {
                assert_eq!(player.supply.get(good), 0, "round {round} good {good:?}");
            }
        }
    }

    fn a136_player_with_resources(
        id: usize,
        wood: u32,
        clay: u32,
        reed: u32,
        stone: u32,
    ) -> Player {
        let mut player = Player::new(id, 0);
        player.supply.wood = wood;
        player.supply.clay = clay;
        player.supply.reed = reed;
        player.supply.stone = stone;
        player
    }

    #[test]
    fn a136_score_contract_tiers_every_player_independently() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        // Contract A136-score: 3/3/3/3 -> +5. Highest reached tier only
        // (1/2/3+ -> 1/3/5); a missing building resource scores nothing,
        // and qualifying players score even when they do not hold A136.
        let mut owner = a136_player_with_resources(0, 3, 3, 3, 3);
        owner.played_cards.push("A136".to_owned());
        let players = vec![
            owner,
            a136_player_with_resources(1, 2, 2, 2, 2),
            a136_player_with_resources(2, 1, 1, 1, 1),
            a136_player_with_resources(3, 3, 3, 3, 0),
        ];
        assert_eq!(
            all_player_end_game_bonuses(&set, &players),
            vec![5, 3, 1, 0],
            "each player scores their own highest reached tier"
        );

        // The holder's own resources do not gate the other players: a
        // non-holder at 3/3/3/3 still receives the 5-point tier.
        let mut broke_holder = a136_player_with_resources(0, 0, 0, 0, 0);
        broke_holder.played_cards.push("A136".to_owned());
        let rich_non_holder = a136_player_with_resources(1, 3, 3, 3, 3);
        assert_eq!(
            all_player_end_game_bonuses(&set, &[broke_holder, rich_non_holder]),
            vec![0, 5],
            "the bonus is awarded to every qualifying player, not the holder"
        );

        // The shared bonuses fold into `card_bonus` in the standings.
        let mut holder = a136_player_with_resources(0, 3, 3, 3, 3);
        holder.played_cards.push("A136".to_owned());
        let players = vec![holder, a136_player_with_resources(1, 1, 1, 1, 1)];
        let standings = crate::score::standings_with_cards(&players, &set);
        assert_eq!(standings.scores[0].categories.get("card_bonus"), Some(&5));
        assert_eq!(standings.scores[1].categories.get("card_bonus"), Some(&1));
    }

    #[test]
    fn a136_reachable_via_default_registry() {
        let registry = crate::registry::build_default_registry().expect("default registry builds");
        let card_id = registry.card_id("A136").expect("A136 has a CardId");
        let card = registry.get(card_id).expect("A136 is retrievable");
        assert_eq!(card.external_id, "A136");
        assert!(card
            .effects
            .iter()
            .any(|effect| matches!(effect, CardEffect::OnPlayGainByRemainingRounds { .. })));
        assert!(card
            .effects
            .iter()
            .any(|effect| matches!(effect, CardEffect::AllPlayerEndGameBonus { .. })));
    }
}

/// A004 幅木 (Baseboards) scenario tests against the printed card text
/// (ledger `card_text`) and the structured contract in
/// `data/bga-card-specs/A004.json` / `data/bga-card-tests/A004.json`.
///
/// Printed text: gain 1 wood immediately per room; if rooms exceed people,
/// gain 1 extra wood; do not keep the card in front — pass it to the left
/// neighbor's hand. Play cost is the alternative 2 food / 1 grain
/// (`play.cost_expr`, base cost still unresolved in the ledger).
///
/// `tests/` is protected for this task, so the executable scenarios live here.
#[cfg(test)]
mod a004_baseboards_tests {
    use super::super::*;
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Tile};

    fn a004_card() -> CardDefinition {
        verified_band_a_cards()
            .into_iter()
            .find(|card| card.id == "A004")
            .expect("A004 must be registered in verified_band_a_cards")
    }

    /// Two-player game with A004 in seat 0's minor-improvement hand.
    /// Hands are fixed 7 occupations + 7 minor improvements per seat.
    fn a004_test_game() -> Game {
        let mut set = verified_basic_card_set(2).expect("verified 2-player set");
        if set.definition("A004").is_none() {
            set.definitions.push(a004_card());
        }

        let mut hand0: Vec<String> = vec!["A004".to_owned()];
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement && hand0.len() < 7 && card.id != "A004" {
                hand0.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand0.len() < 14 {
                hand0.push(card.id.clone());
            }
        }

        let mut hand1: Vec<String> = Vec::new();
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand1.len() < 7 && !hand0.contains(&card.id) {
                hand1.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement
                && hand1.len() < 14
                && !hand0.contains(&card.id)
            {
                hand1.push(card.id.clone());
            }
        }

        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            set,
            vec![hand0, hand1],
            0,
        )
        .expect("A004 scenario game setup")
    }

    /// Replace one empty-ish farm cell with a room so `rooms()` is predictable.
    /// Default Player::new already places rooms on cells 0 and 5 (2 rooms).
    fn set_extra_rooms(game: &mut Game, cells: &[usize]) {
        for &cell in cells {
            game.public.players[0].farm[cell].tile = Tile::Room;
        }
    }

    fn play_a004(game: &mut Game, option: usize) -> Result<(), String> {
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinorChoice {
                card_id: "A004".into(),
                option,
            },
        })
    }

    #[test]
    fn a004_definition_matches_the_printed_text() {
        let card = a004_card();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.points, 0, "A004 prints 0 points");
        assert!(
            card.cost.is_empty(),
            "base cost is unknown on the ledger; the alternative rides OnPlayPayAlternativeCost"
        );
        let expected_options = vec![vec![(Good::Food, 2)], vec![(Good::Grain, 1)]];
        assert!(
            card.effects.iter().any(|effect| matches!(
                effect,
                CardEffect::OnPlayPayAlternativeCost { options }
                    if *options == expected_options
            )),
            "alternative cost must stay 2 food / 1 grain"
        );
        assert!(
            card.effects.iter().any(|effect| matches!(
                effect,
                CardEffect::OnPlayGainWoodPerRoomPlusExtraIfRoomsExceedPeople
            )),
            "per-room wood plus rooms>people extra"
        );
        assert!(
            card.effects
                .iter()
                .any(|effect| matches!(effect, CardEffect::PostPlayPassLeft)),
            "printed text: pass the card to the left neighbor"
        );
        assert_eq!(
            crate::post_play_destination::effective_post_play_target(&card),
            crate::post_play_destination::PostPlayTarget::LeftNeighborHand
        );
    }

    /// Contract A004-normal: rooms 3 > people 2 → 3 + 1 = 4 wood.
    #[test]
    fn a004_normal_rooms_exceed_people_gains_extra_wood() {
        let mut game = a004_test_game();
        set_extra_rooms(&mut game, &[1]);
        game.public.players[0].family = 2;
        game.public.players[0].supply.grain = 1;
        assert_eq!(game.public.players[0].rooms(), 3);

        play_a004(&mut game, 1).expect("play A004 with 1 grain");

        let p0 = &game.public.players[0];
        assert_eq!(p0.supply.grain, 0, "grain option paid");
        assert_eq!(p0.supply.wood, 4, "3 rooms + 1 extra");
    }

    /// Contract A004-no-bonus: rooms 2 < people 3 → base 2 wood, no extra.
    #[test]
    fn a004_no_bonus_rooms_not_exceeding_people() {
        let mut game = a004_test_game();
        game.public.players[0].family = 3;
        game.public.players[0].supply.grain = 1;
        assert_eq!(game.public.players[0].rooms(), 2);

        play_a004(&mut game, 1).expect("play A004 with 1 grain");

        let p0 = &game.public.players[0];
        assert_eq!(p0.supply.grain, 0);
        assert_eq!(
            p0.supply.wood, 2,
            "per-room base only; rooms_exceed_people is false"
        );
    }

    /// Boundary: rooms == people is NOT rooms_exceed_people (strict >).
    #[test]
    fn a004_boundary_rooms_equal_people_has_no_extra() {
        let mut game = a004_test_game();
        game.public.players[0].family = 2;
        game.public.players[0].supply.grain = 1;
        assert_eq!(game.public.players[0].rooms(), 2);

        play_a004(&mut game, 1).expect("play A004 at rooms == people");

        let p0 = &game.public.players[0];
        assert_eq!(p0.supply.wood, 2, "boundary: equal rooms/people, no +1");
    }

    /// Alternative cost option 0: exactly 2 food.
    #[test]
    fn a004_pays_two_food_option() {
        let mut game = a004_test_game();
        game.public.players[0].family = 2;
        game.public.players[0].supply.food = 2;
        game.public.players[0].supply.grain = 1;

        play_a004(&mut game, 0).expect("play A004 paying 2 food");

        let p0 = &game.public.players[0];
        assert_eq!(p0.supply.food, 0, "exactly 2 food paid");
        assert_eq!(
            p0.supply.grain, 1,
            "grain option must not be consumed when food is chosen"
        );
        assert_eq!(p0.supply.wood, 2, "rooms == people, base only");
    }

    /// Alternative cost option 1: exactly 1 grain.
    #[test]
    fn a004_pays_one_grain_option() {
        let mut game = a004_test_game();
        game.public.players[0].family = 2;
        game.public.players[0].supply.food = 2;
        game.public.players[0].supply.grain = 1;

        play_a004(&mut game, 1).expect("play A004 paying 1 grain");

        let p0 = &game.public.players[0];
        assert_eq!(p0.supply.grain, 0, "exactly 1 grain paid");
        assert_eq!(
            p0.supply.food, 2,
            "food option must not be consumed when grain is chosen"
        );
        assert_eq!(p0.supply.wood, 2);
    }

    /// Neither alternative is affordable → fail closed before any effect:
    /// no wood, no pass, card stays in hand.
    #[test]
    fn a004_insufficient_cost_rejects_play_before_any_gain() {
        let mut game = a004_test_game();
        game.public.players[0].family = 2;
        game.public.players[0].supply.food = 1;
        game.public.players[0].supply.grain = 0;

        let err = play_a004(&mut game, 0).expect_err("2-food option needs 2 food");
        assert!(
            err.contains("cannot pay chosen alternative cost"),
            "unexpected error: {err}"
        );

        let p0 = &game.public.players[0];
        assert_eq!(p0.supply.food, 1, "failed play must not charge food");
        assert_eq!(p0.supply.wood, 0, "no on-play wood without a legal play");
        assert!(
            p0.played_cards.iter().all(|id| id != "A004"),
            "card must not enter the played area"
        );
        assert!(
            game.cards.hands[0].iter().any(|id| id == "A004"),
            "card stays in the owner's hand after a rejected play"
        );
        assert!(
            game.cards.hands[1].iter().all(|id| id != "A004"),
            "pass-left must not run on a rejected play"
        );
    }

    /// The chosen option is unaffordable even though the other option would be:
    /// fail closed on the explicit choice, without charging anything.
    #[test]
    fn a004_chosen_option_must_itself_be_affordable() {
        let mut game = a004_test_game();
        game.public.players[0].family = 2;
        game.public.players[0].supply.food = 0;
        game.public.players[0].supply.grain = 1;

        // Grain could pay option 1, but the action data demands option 0 (2 food).
        let err = play_a004(&mut game, 0).expect_err("food option with only grain");
        assert!(
            err.contains("cannot pay chosen alternative cost"),
            "unexpected error: {err}"
        );

        let p0 = &game.public.players[0];
        assert_eq!(p0.supply.grain, 1, "unchosen grain must stay in stock");
        assert_eq!(p0.supply.food, 0);
        assert_eq!(p0.supply.wood, 0);
        assert!(game.cards.hands[0].iter().any(|id| id == "A004"));
        assert!(game.cards.hands[1].iter().all(|id| id != "A004"));
    }

    /// Grain option with empty stock also fails closed.
    #[test]
    fn a004_grain_option_without_grain_rejects_play() {
        let mut game = a004_test_game();
        game.public.players[0].family = 2;
        game.public.players[0].supply.food = 5;
        game.public.players[0].supply.grain = 0;

        let err = play_a004(&mut game, 1).expect_err("grain option needs 1 grain");
        assert!(
            err.contains("cannot pay chosen alternative cost"),
            "unexpected error: {err}"
        );

        let p0 = &game.public.players[0];
        assert_eq!(p0.supply.food, 5, "food is irrelevant to the grain option");
        assert_eq!(p0.supply.wood, 0);
        assert!(game.cards.hands[0].iter().any(|id| id == "A004"));
    }

    /// A004 carries OnPlayPayAlternativeCost, so plain PlayMinor must fail closed.
    #[test]
    fn a004_plain_play_minor_requires_explicit_cost_choice() {
        let mut game = a004_test_game();
        game.public.players[0].family = 2;
        game.public.players[0].supply.grain = 1;

        let err = game
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "A004".into(),
                },
            })
            .expect_err("plain PlayMinor must reject alternative-cost cards");
        assert!(err.contains("requires a choice"), "unexpected error: {err}");
        assert_eq!(game.public.players[0].supply.grain, 1, "nothing paid");
        assert_eq!(game.public.players[0].supply.wood, 0, "nothing gained");
        assert!(game.cards.hands[0].iter().any(|id| id == "A004"));
    }

    /// Timing chain on a successful play:
    /// cost validated before any effect, wood granted for the owner during play,
    /// then the card leaves the front and passes left (printed destination).
    #[test]
    fn a004_timing_cost_then_gain_then_pass_left() {
        let mut game = a004_test_game();
        set_extra_rooms(&mut game, &[1]);
        game.public.players[0].family = 2;
        game.public.players[0].supply.grain = 1;
        game.public.players[0].supply.food = 0;

        // Precondition: card is in seat 0's hand, not played, no wood yet.
        assert!(game.cards.hands[0].iter().any(|id| id == "A004"));
        assert_eq!(game.public.players[0].supply.wood, 0);

        play_a004(&mut game, 1).expect("successful A004 play");

        let p0 = &game.public.players[0];
        // 1) Cost paid (grain option).
        assert_eq!(p0.supply.grain, 0, "cost paid exactly once");
        // 2) On-play gain for the owner: 3 rooms + 1 extra while rooms > people.
        assert_eq!(p0.supply.wood, 4, "gain uses rooms at play time");
        // 3) Card is not kept in front and is not still in the owner's hand.
        assert!(
            p0.played_cards.iter().all(|id| id != "A004"),
            "printed text: do not keep the card in front"
        );
        assert!(
            game.cards.hands[0].iter().all(|id| id != "A004"),
            "card left the owner's hand"
        );
        // 4) Pass left: seat 1 (clockwise next) receives the card.
        assert!(
            game.cards.hands[1].iter().any(|id| id == "A004"),
            "card must land in the left neighbor's hand"
        );
        // The gain and the pass are one play transaction: both hold together.
        assert_eq!(p0.supply.wood, 4);
        assert!(game.cards.hands[1].iter().any(|id| id == "A004"));
    }

    /// Once-per-play: after the card passes left it is gone from the original
    /// hand, so seat 0 cannot play it again (and no second wood grant lands).
    #[test]
    fn a004_cannot_be_replayed_from_the_original_hand() {
        let mut game = a004_test_game();
        game.public.players[0].family = 2;
        game.public.players[0].supply.grain = 2;

        play_a004(&mut game, 1).expect("first play");
        assert_eq!(game.public.players[0].supply.wood, 2);
        assert_eq!(game.public.players[0].supply.grain, 1);
        assert!(
            game.cards.hands[0].iter().all(|id| id != "A004"),
            "card must leave seat 0's hand on the first play"
        );
        assert!(
            game.cards.hands[1].iter().any(|id| id == "A004"),
            "left neighbor holds the card"
        );

        // A second PlayMinorChoice from seat 0 fails (the card is no longer in
        // hand; MeetingPlace is also already occupied for this round).
        let err = play_a004(&mut game, 1).expect_err("card already left hand 0");
        assert!(!err.is_empty(), "second attempt must be rejected: {err}");
        assert_eq!(
            game.public.players[0].supply.wood, 2,
            "no second wood grant"
        );
        assert_eq!(
            game.public.players[0].supply.grain, 1,
            "only one grain was spent"
        );
        assert!(
            game.cards.hands[1].iter().any(|id| id == "A004"),
            "card stays with the left neighbor"
        );
    }
}

#[cfg(test)]
mod a045_scenarios {
    use super::{verified_band_a_cards, CardKind};
    use crate::cards::verified_basic_card_set;
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, House, Space};

    const POND: &str = "A045";

    fn game_with_pond() -> Game {
        let mut set = verified_basic_card_set(2).unwrap();
        if set.definition(POND).is_none() {
            set.definitions.push(
                verified_band_a_cards()
                    .into_iter()
                    .find(|card| card.id == POND)
                    .unwrap(),
            );
        }
        let mut hands = vec![vec![POND.to_owned()], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut cards = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != POND);
            for (seat, hand) in hands.iter_mut().enumerate() {
                let count = 7 - usize::from(seat == 0 && kind == CardKind::MinorImprovement);
                hand.extend(cards.by_ref().take(count).map(|card| card.id.clone()));
            }
        }
        Game::with_cards_and_hands_with_start_player(Config::default(), set, hands, 0).unwrap()
    }

    #[test]
    fn a045_must_pay_before_collecting_food_from_meeting_place() {
        let mut game = game_with_pond();
        let space = Space::MeetingPlace;
        let play = Action {
            space,
            detail: Detail::PlayMinor {
                card_id: POND.to_owned(),
            },
        };
        assert!(game.available_spaces().contains(&space));
        assert_eq!(game.public.players[0].house, House::Wood);
        game.public.accumulations.insert(space, 2);
        game.public.players[0].supply.food = 0;

        let before = game.save_json().unwrap();
        assert!(game.apply(play.clone()).is_err());
        assert_eq!(game.save_json().unwrap(), before);

        // Exactly one food on hand suffices. The two food on the space is
        // collected only after the printed cost has been paid.
        game.public.players[0].supply.food = 1;
        game.apply(play).unwrap();
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.food, 2);
        assert!(!game.public.accumulations.contains_key(&space));
        assert!(!game.cards.hands[0].iter().any(|id| id == POND));
        assert!(owner.played_cards.iter().any(|id| id == POND));
        assert!(owner.round_space_deliveries.is_empty());
    }
}

#[cfg(test)]
mod a069_scenarios {
    use super::{verified_band_a_cards, CardKind};
    use crate::card_events::{dispatch_play, dispatch_start_round};
    use crate::cards::{can_play, verified_basic_card_set, CardSet, CardState};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Player, RoundCard, RoundSpacePayload, Space};
    use std::collections::{BTreeMap, BTreeSet};

    const A069: &str = "A069";

    fn dispatch_set() -> CardSet {
        let definitions: Vec<_> = verified_band_a_cards()
            .into_iter()
            .filter(|card| matches!(card.id.as_str(), "A044" | "A069" | "A099" | "A101" | "A106"))
            .collect();
        assert_eq!(definitions.len(), 5, "A069 test cards must exist in band A");
        CardSet { definitions }
    }

    fn dispatch_play_a069(round: u8) -> (CardSet, Vec<Player>) {
        let set = dispatch_set();
        let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
        players[0].played_cards = vec!["A099".to_owned(), "A101".to_owned(), A069.to_owned()];
        let mut cards = CardState::default();
        let mut improvement_market = Vec::new();
        let mut delayed_well = BTreeMap::new();
        let mut event_budget = 64;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        let used_spaces = BTreeSet::new();
        dispatch_play(
            &set,
            0,
            A069,
            0,
            &mut cards,
            &mut players,
            &mut improvement_market,
            &mut delayed_well,
            round,
            &used_spaces,
            &mut event_budget,
            &mut card_uses,
            &card_use_limits,
            &mut pending,
            true,
        )
        .expect("A069 on-play dispatch must succeed");
        (set, players)
    }

    fn start_dispatch_round(set: &CardSet, players: &mut [Player], round: u8) {
        let mut cards = CardState::default();
        let mut improvement_market = Vec::new();
        let mut delayed_well = BTreeMap::new();
        let used_spaces = BTreeSet::new();
        let mut accumulations = BTreeMap::new();
        let mut event_budget = 64;
        let mut card_uses = BTreeMap::new();
        let mut card_uses_game = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        let revealed = [RoundCard::MajorImprovement];
        let _ = dispatch_start_round(
            set,
            players,
            &mut cards,
            &mut improvement_market,
            &mut delayed_well,
            round,
            &used_spaces,
            &mut accumulations,
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            &revealed,
        )
        .expect("round-start dispatch must succeed");
    }

    fn scheduled_rounds(player: &Player, card_id: &str) -> Vec<u8> {
        player
            .round_space_deliveries
            .iter()
            .filter(|(_, entries)| entries.iter().any(|entry| entry.card_id == card_id))
            .map(|(round, _)| *round)
            .collect()
    }

    fn game_with_a069_hands(seat0_occs: &[&str], seat1_occs: &[&str]) -> Game {
        let band_a = verified_band_a_cards();
        let mut definitions = verified_basic_card_set(2)
            .expect("two-player basic set")
            .definitions;
        for id in ["A069", "A099", "A101", "A104", "A106"] {
            definitions.retain(|card| card.id != id);
            let card = band_a
                .iter()
                .find(|card| card.id == id)
                .unwrap_or_else(|| panic!("{id} must exist in band A"));
            definitions.push(card.clone());
        }
        let card_set = CardSet { definitions };
        let other_occs: Vec<_> = card_set
            .definitions
            .iter()
            .filter(|card| {
                card.kind == CardKind::Occupation
                    && !seat0_occs.contains(&card.id.as_str())
                    && !seat1_occs.contains(&card.id.as_str())
            })
            .map(|card| card.id.clone())
            .collect();
        let need0 = 7 - seat0_occs.len();
        let need1 = 7 - seat1_occs.len();
        assert!(other_occs.len() >= need0 + need1);
        let mut first_occs: Vec<_> = seat0_occs.iter().map(|id| (*id).to_owned()).collect();
        first_occs.extend(other_occs[..need0].iter().cloned());
        let mut second_occs: Vec<_> = seat1_occs.iter().map(|id| (*id).to_owned()).collect();
        second_occs.extend(other_occs[need0..need0 + need1].iter().cloned());

        let other_minors: Vec<_> = card_set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement && card.id != A069)
            .map(|card| card.id.clone())
            .collect();
        assert!(other_minors.len() >= 13);
        let mut first_minors = vec![A069.to_owned()];
        first_minors.extend(other_minors[..6].iter().cloned());
        let second_minors = other_minors[6..13].to_vec();

        let hands = vec![
            [first_occs, first_minors].concat(),
            [second_occs, second_minors].concat(),
        ];
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 19,
                additional_action_space_enabled: false,
            },
            card_set,
            hands,
            0,
        )
        .expect("A069 two-player game")
    }

    fn apply_round(game: &mut Game, target_round: u8, mut queues: [Vec<Action>; 2]) {
        let mut steps = 0;
        while game.public.round < target_round {
            let active = game.public.active_player;
            let action = queues[active].remove(0);
            game.apply(action).expect("scheduled action must apply");
            steps += 1;
            assert!(steps <= 4, "round must advance within four actions");
        }
    }

    fn plain(space: Space) -> Action {
        Action {
            space,
            detail: Detail::None,
        }
    }

    fn play_occ(card_id: &str) -> Action {
        Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: card_id.to_owned(),
            },
        }
    }

    fn play_a069() -> Action {
        Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: A069.to_owned(),
            },
        }
    }

    #[test]
    fn a069_cutoff_boundaries_for_rounds_six_seven_ten_eleven_and_fourteen() {
        let cases = [
            (6u8, vec![10u8, 13]),
            (7, vec![11, 14]),
            (10, vec![14]),
            (11, vec![]),
            (14, vec![]),
        ];
        for (play_round, expected) in cases {
            let (set, mut players) = dispatch_play_a069(play_round);
            assert_eq!(
                scheduled_rounds(&players[0], A069),
                expected,
                "play round {play_round}"
            );
            assert_eq!(players[0].supply.vegetable, 0, "round {play_round}");
            assert_eq!(players[1].supply.vegetable, 0, "round {play_round}");

            let mut collected = 0u32;
            for round in (play_round + 1)..=14 {
                start_dispatch_round(&set, &mut players, round);
                if expected.contains(&round) {
                    collected += 1;
                }
                assert_eq!(
                    players[0].supply.vegetable, collected,
                    "play {play_round}, start {round}"
                );
                assert_eq!(players[1].supply.vegetable, 0);
            }
            assert!(
                scheduled_rounds(&players[0], A069).is_empty(),
                "play round {play_round} must clear deliveries"
            );
        }
    }

    #[test]
    fn a069_preserves_other_cards_delivery_and_counts_only_played_occupations() {
        let set = dispatch_set();
        let card = set.definition(A069).expect("A069 definition");

        let mut player = Player::new(0, 0);
        player.supply.wood = 2;
        player.played_cards = vec!["A044".to_owned(), "A099".to_owned()];
        assert!(
            !can_play(&set, card, &player, 3, 0),
            "minor improvement must not count as an occupation"
        );
        player.played_cards = vec!["A099".to_owned(), "A101".to_owned(), "A106".to_owned()];
        assert!(
            can_play(&set, card, &player, 3, 0),
            "three occupations satisfy occupation_count_gte(2)"
        );

        let (set, mut players) = dispatch_play_a069(3);
        let food = RoundSpacePayload::Good {
            good: Good::Food,
            amount: 1,
        };
        players[0].schedule_round_space_delivery(7, "A044", food);
        players[0].schedule_round_space_delivery(10, "A044", food);

        start_dispatch_round(&set, &mut players, 7);
        assert_eq!(players[0].supply.vegetable, 1);
        assert_eq!(players[0].supply.food, 0, "A044 not yet in play");
        assert_eq!(scheduled_rounds(&players[0], "A044"), vec![7, 10]);
        assert_eq!(scheduled_rounds(&players[0], A069), vec![10, 12]);

        players[0].played_cards.push("A044".to_owned());
        start_dispatch_round(&set, &mut players, 10);
        assert_eq!(players[0].supply.vegetable, 2);
        assert_eq!(players[0].supply.food, 1);
        assert_eq!(
            scheduled_rounds(&players[0], "A044"),
            vec![7],
            "round 10 clears only round 10; uncollected round 7 A044 delivery remains"
        );
        assert!(
            !players[0].round_space_deliveries.contains_key(&10),
            "round 10 entry must be removed once both cards collect"
        );
        assert_eq!(scheduled_rounds(&players[0], A069), vec![12]);
        assert_eq!(players[1].supply.vegetable, 0);
    }

    #[test]
    fn a069_rejects_one_occupation_hand_and_opponent_occupations() {
        let mut game = game_with_a069_hands(&["A099", "A101"], &["A106", "A104"]);
        apply_round(
            &mut game,
            2,
            [
                vec![plain(Space::Forest), plain(Space::DayLaborer)],
                vec![play_occ("A106"), plain(Space::ClayPit)],
            ],
        );
        apply_round(
            &mut game,
            3,
            [
                vec![plain(Space::DayLaborer), plain(Space::ClayPit)],
                vec![play_occ("A104"), plain(Space::ReedBank)],
            ],
        );

        let before_zero = game.save_json().expect("snapshot before 0-occ play");
        assert!(game.apply(play_a069()).is_err());
        assert_eq!(
            game.save_json().expect("snapshot after 0-occ reject"),
            before_zero,
            "hand and opponent occupations must not satisfy A069"
        );

        apply_round(
            &mut game,
            4,
            [
                vec![play_occ("A099"), plain(Space::ClayPit)],
                vec![plain(Space::DayLaborer), plain(Space::ReedBank)],
            ],
        );

        let before_one = game.save_json().expect("snapshot before 1-occ play");
        assert!(game.apply(play_a069()).is_err());
        assert_eq!(
            game.save_json().expect("snapshot after 1-occ reject"),
            before_one,
            "one played occupation must be rejected transactionally"
        );

        apply_round(
            &mut game,
            5,
            [
                vec![play_occ("A101"), plain(Space::DayLaborer)],
                vec![plain(Space::Fishing), plain(Space::ClayPit)],
            ],
        );

        assert_eq!(game.public.players[0].supply.wood, 3);
        game.apply(play_a069())
            .expect("two played occupations and 3 wood permit A069");
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.wood, 1, "only exact cost of 2 wood is paid");
        assert_eq!(owner.supply.vegetable, 0, "no immediate vegetable gain");
        assert_eq!(owner.card_points, 0, "A069 has 0 printed points");
        assert!(!game.cards.hands[0].iter().any(|id| id == A069));
        assert!(owner.played_cards.iter().any(|id| id == A069));
        assert_eq!(scheduled_rounds(owner, A069), vec![9, 12, 14]);
        assert_eq!(game.public.players[1].supply.vegetable, 0);
        assert!(game.public.players[1].round_space_deliveries.is_empty());
    }

    #[test]
    fn a069_engine_play_advances_rounds_collects_at_start_and_survives_save_load() {
        let mut game = game_with_a069_hands(&["A099", "A101"], &[]);
        apply_round(
            &mut game,
            2,
            [
                vec![play_occ("A099"), plain(Space::Forest)],
                vec![plain(Space::DayLaborer), plain(Space::ClayPit)],
            ],
        );
        apply_round(
            &mut game,
            3,
            [
                vec![play_occ("A101"), plain(Space::DayLaborer)],
                vec![plain(Space::Fishing), plain(Space::ReedBank)],
            ],
        );

        game.apply(play_a069()).expect("play A069 in round 3");
        assert_eq!(game.public.players[0].supply.wood, 1);
        assert_eq!(game.public.players[0].supply.vegetable, 0);
        assert_eq!(game.public.players[0].card_points, 0);
        assert_eq!(
            scheduled_rounds(&game.public.players[0], A069),
            vec![7, 10, 12]
        );

        let saved = game.save_json().expect("save after playing A069");
        let saved_state_hash = game.state_hash();
        let saved_integrity = game.integrity_hash();
        let mut game = Game::load_json(&saved).expect("reload A069 schedule");
        assert_eq!(game.state_hash(), saved_state_hash);
        assert_eq!(game.integrity_hash(), saved_integrity);
        assert_eq!(
            scheduled_rounds(&game.public.players[0], A069),
            vec![7, 10, 12]
        );

        game.apply(plain(Space::Fishing)).expect("P1 r3 turn 1");
        game.apply(plain(Space::DayLaborer)).expect("P0 r3 turn 2");
        game.apply(plain(Space::Forest)).expect("P1 r3 turn 2");
        assert_eq!(game.public.round, 4);
        assert_eq!(game.public.players[0].supply.vegetable, 0);

        #[allow(clippy::type_complexity)]
        let schedules: [(u8, u32, &[u8], [Vec<Action>; 2]); 9] = [
            (
                5,
                0,
                &[7, 10, 12],
                [
                    vec![plain(Space::Fishing), plain(Space::DayLaborer)],
                    vec![plain(Space::ClayPit), plain(Space::ReedBank)],
                ],
            ),
            (
                6,
                0,
                &[7, 10, 12],
                [
                    vec![plain(Space::DayLaborer), plain(Space::Forest)],
                    vec![plain(Space::Fishing), plain(Space::ClayPit)],
                ],
            ),
            (
                7,
                1,
                &[10, 12],
                [
                    vec![plain(Space::DayLaborer), plain(Space::Forest)],
                    vec![plain(Space::Fishing), plain(Space::ClayPit)],
                ],
            ),
            (
                8,
                1,
                &[10, 12],
                [
                    vec![plain(Space::DayLaborer), plain(Space::Forest)],
                    vec![plain(Space::Fishing), plain(Space::ClayPit)],
                ],
            ),
            (
                9,
                1,
                &[10, 12],
                [
                    vec![plain(Space::DayLaborer), plain(Space::Forest)],
                    vec![plain(Space::Fishing), plain(Space::ClayPit)],
                ],
            ),
            (
                10,
                2,
                &[12],
                [
                    vec![plain(Space::DayLaborer), plain(Space::Forest)],
                    vec![plain(Space::Fishing), plain(Space::ClayPit)],
                ],
            ),
            (
                11,
                2,
                &[12],
                [
                    vec![plain(Space::Forest), plain(Space::ClayPit)],
                    vec![plain(Space::DayLaborer), plain(Space::Fishing)],
                ],
            ),
            (
                12,
                3,
                &[],
                [
                    vec![plain(Space::Forest), plain(Space::ClayPit)],
                    vec![plain(Space::DayLaborer), plain(Space::Fishing)],
                ],
            ),
            (
                13,
                3,
                &[],
                [
                    vec![plain(Space::Forest), plain(Space::ClayPit)],
                    vec![plain(Space::DayLaborer), plain(Space::Fishing)],
                ],
            ),
        ];

        for (target, expected_veg, expected_pending, queues) in schedules {
            apply_round(&mut game, target, queues);
            assert_eq!(game.public.round, target);
            assert_eq!(
                game.public.players[0].supply.vegetable, expected_veg,
                "round {target} start vegetable"
            );
            assert_eq!(
                scheduled_rounds(&game.public.players[0], A069),
                expected_pending,
                "round {target} pending deliveries"
            );
            assert_eq!(
                game.public.players[1].supply.vegetable, 0,
                "round {target} non-owner vegetable"
            );
        }

        let final_save = game.save_json().expect("final save after collections");
        let reloaded = Game::load_json(&final_save).expect("final replay check");
        assert_eq!(reloaded.public.players[0].supply.vegetable, 3);
        assert!(scheduled_rounds(&reloaded.public.players[0], A069).is_empty());
    }
}

/// A138 scenarios use the unchanged production definition and inert hand
/// fillers, so unrelated cards cannot mask the printed optional exchange.
#[cfg(test)]
mod a138_scenario_tests {
    use super::verified_band_a_cards;
    use crate::cards::{CardDefinition, CardKind, CardSet, PostPlayDestination};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    // Keep failures readable through the Checks API even when the Actions
    // log download host is unavailable. This hook is local to A138 scenarios;
    // it does not replace the process-wide panic hook or create artifacts.
    fn report_failure(scenario: fn()) {
        if let Err(panic) = std::panic::catch_unwind(scenario) {
            let message = panic
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| panic.downcast_ref::<&str>().copied())
                .unwrap_or("A138 scenario panicked without a string message")
                .replace('%', "%25")
                .replace('\r', "%0D")
                .replace('\n', "%0A");
            eprintln!("::error title=A138 scenario failure::{message}");
            std::panic::resume_unwind(panic);
        }
    }

    fn game_with_a138(players: usize, in_play: bool) -> Game {
        let card = verified_band_a_cards()
            .into_iter()
            .find(|card| card.id == "A138")
            .expect("production A138 definition");
        let mut definitions = vec![card];
        let mut hands = vec![Vec::new(); players];
        for (seat, hand) in hands.iter_mut().enumerate() {
            for index in 0..7 {
                for (prefix, kind) in [
                    ("OCC", CardKind::Occupation),
                    ("MIN", CardKind::MinorImprovement),
                ] {
                    let id = format!("A138_PAD_{prefix}_{seat}_{index}");
                    definitions.push(CardDefinition {
                        id: id.clone(),
                        kind,
                        cost: vec![],
                        points: 0,
                        effects: vec![],
                        use_limit: None,
                        post_play: PostPlayDestination::PlayedArea,
                    });
                    hand.push(id);
                }
            }
        }
        hands[0][0] = "A138".into();
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players,
                seed: 0xA138,
                additional_action_space_enabled: false,
            },
            CardSet { definitions },
            hands,
            0,
        )
        .expect("three/four-player fixture with unchanged eligibility guard");
        if in_play {
            game.cards.hands[0].retain(|id| id != "A138");
            game.public.players[0].hand_size = game.cards.hands[0].len() as u32;
            game.public.players[0].played_cards.push("A138".into());
        }
        game.public.players[0].supply.set(Good::Wood, 1);
        game.public.players[0].supply.set(Good::Food, 7);
        game.public.players[0].supply.set(Good::Reed, 2);
        game.public.accumulations.insert(Space::Fishing, 3);
        game
    }

    fn action(space: Space) -> Action {
        Action {
            space,
            detail: Detail::None,
        }
    }

    fn goods(game: &Game, seat: usize) -> (u32, u32, u32) {
        let supply = &game.public.players[seat].supply;
        (
            supply.get(Good::Wood),
            supply.get(Good::Food),
            supply.get(Good::Reed),
        )
    }

    fn fish_and_pause(game: &mut Game) {
        let Transition::Paused(decision) = game
            .apply_with_decisions(action(Space::Fishing))
            .expect("Fishing succeeds")
        else {
            panic!("affordable owner Fishing must offer A138");
        };
        assert_eq!(decision.player, 0);
        match &decision.kind {
            PendingKind::Custom {
                source_card,
                payload,
            } => {
                assert_eq!(source_card, "A138");
                assert_eq!(payload["type"], "after_worker_optional");
                assert_eq!(payload["action"], "optional_food_per_person_and_good");
            }
            other => panic!("unexpected decision: {other:?}"),
        }
        assert!(game.pending.is_some());
        assert_eq!(
            game.public
                .accumulations
                .get(&Space::Fishing)
                .copied()
                .unwrap_or(0),
            0
        );
    }

    fn resolve(game: &mut Game, confirmed: bool) {
        assert_eq!(
            game.resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({ "confirmed": confirmed }),
            })
            .expect("A138 resolves and resumes"),
            Transition::Completed
        );
        assert!(game.pending.is_none());
    }

    #[test]
    fn a138_accept_pays_exactly_one_wood_and_counts_owner_family_not_players_or_workers() {
        report_failure(accept_scenario);
    }

    fn accept_scenario() {
        for players in [3, 4] {
            // Family and player-count boundaries deliberately differ. These
            // effect fixtures model a grown family; no growth action is tested.
            for family in [2, 3, 5] {
                for wood in [1, 3] {
                    let mut game = game_with_a138(players, true);
                    game.public.players[0].family = family;
                    game.public.work_quota[0] = family;
                    game.public.players[0].supply.set(Good::Wood, wood);
                    let others_before: Vec<_> = (1..players).map(|p| goods(&game, p)).collect();
                    fish_and_pause(&mut game);
                    // Fishing's three food are collected before the offer;
                    // neither the payment nor A138's gains happen yet.
                    assert_eq!(goods(&game, 0), (wood, 10, 2));
                    // Post-work bookkeeping is committed only on resume.
                    assert_eq!(game.public.workers_placed[0], 0);
                    resolve(&mut game, true);
                    assert_eq!(goods(&game, 0), (wood - 1, 10 + u32::from(family), 3));
                    assert_eq!(game.public.active_player, 1);
                    assert_eq!(game.public.workers_placed[0], 1);
                    assert_eq!(
                        (1..players).map(|p| goods(&game, p)).collect::<Vec<_>>(),
                        others_before,
                        "only the owner receives the exchange"
                    );
                }
            }
        }
    }

    #[test]
    fn a138_decline_pays_nothing_and_keeps_only_fishing_food() {
        report_failure(decline_scenario);
    }

    fn decline_scenario() {
        let mut game = game_with_a138(3, true);
        fish_and_pause(&mut game);
        assert_eq!(goods(&game, 0), (1, 10, 2));
        resolve(&mut game, false);
        assert_eq!(goods(&game, 0), (1, 10, 2));
        assert_eq!(game.public.active_player, 1);
        assert!(game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({ "confirmed": true }),
            })
            .is_err());
        assert_eq!(goods(&game, 0), (1, 10, 2), "cannot resolve twice");
    }

    #[test]
    fn a138_zero_wood_never_offers_exchange_even_with_other_resources() {
        report_failure(unaffordable_scenario);
    }

    fn unaffordable_scenario() {
        let mut game = game_with_a138(3, true);
        game.public.players[0].supply.set(Good::Wood, 0);
        game.public.players[0].supply.set(Good::Clay, 9);
        game.public.players[0].supply.set(Good::Stone, 9);
        assert_eq!(
            game.apply_with_decisions(action(Space::Fishing)).unwrap(),
            Transition::Completed
        );
        assert!(game.pending.is_none());
        assert_eq!(goods(&game, 0), (0, 10, 2));
        assert_eq!(game.public.players[0].supply.get(Good::Clay), 9);
        assert_eq!(game.public.players[0].supply.get(Good::Stone), 9);
    }

    #[test]
    fn a138_other_spaces_do_not_trigger_even_when_they_give_wood_food_or_reed() {
        report_failure(other_spaces_scenario);
    }

    fn other_spaces_scenario() {
        for (space, delta) in [
            (Space::Forest, (3, 0, 0)),
            (Space::DayLaborer, (0, 2, 0)),
            (Space::ReedBank, (0, 0, 1)),
        ] {
            let mut game = game_with_a138(3, true);
            if space != Space::DayLaborer {
                game.public
                    .accumulations
                    .insert(space, if space == Space::Forest { 3 } else { 1 });
            }
            assert_eq!(
                game.apply_with_decisions(action(space)).unwrap(),
                Transition::Completed
            );
            assert!(game.pending.is_none(), "{space:?} must not offer A138");
            assert_eq!(goods(&game, 0), (1 + delta.0, 7 + delta.1, 2 + delta.2));
        }
    }

    #[test]
    fn a138_another_players_fishing_neither_offers_nor_rewards_the_owner() {
        report_failure(other_player_scenario);
    }

    fn other_player_scenario() {
        let mut game = game_with_a138(3, true);
        game.public.players[1].supply.set(Good::Wood, 1);
        game.apply(action(Space::DayLaborer)).unwrap();
        let owner_before = goods(&game, 0);
        let visitor_before = goods(&game, 1);
        assert_eq!(
            game.apply_with_decisions(action(Space::Fishing)).unwrap(),
            Transition::Completed
        );
        assert!(game.pending.is_none());
        assert_eq!(goods(&game, 0), owner_before);
        assert_eq!(
            goods(&game, 1),
            (visitor_before.0, visitor_before.1 + 3, visitor_before.2)
        );
    }

    #[test]
    fn a138_in_hand_does_not_trigger_and_playing_it_grants_no_immediate_goods() {
        report_failure(play_timing_scenario);
    }

    fn play_timing_scenario() {
        let mut unplayed = game_with_a138(3, false);
        assert_eq!(
            unplayed
                .apply_with_decisions(action(Space::Fishing))
                .unwrap(),
            Transition::Completed
        );
        assert_eq!(goods(&unplayed, 0), (1, 10, 2));
        assert!(unplayed.pending.is_none());

        let mut played = game_with_a138(3, false);
        assert_eq!(
            played
                .apply_with_decisions(Action {
                    space: Space::Lessons,
                    detail: Detail::PlayOccupation {
                        card_id: "A138".into(),
                    },
                })
                .unwrap(),
            Transition::Completed
        );
        assert!(played.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "A138"));
        assert_eq!(goods(&played, 0), (1, 7, 2), "first occupation is free");
        played.apply(action(Space::Forest)).unwrap();
        played.apply(action(Space::ClayPit)).unwrap();
        fish_and_pause(&mut played);
        assert_eq!(goods(&played, 0), (1, 10, 2));
        resolve(&mut played, true);
        assert_eq!(goods(&played, 0), (0, 12, 3));
    }

    #[test]
    fn a138_every_use_offers_again_next_round_after_accepting_or_declining() {
        report_failure(every_use_scenario);
    }

    fn every_use_scenario() {
        for confirmed in [true, false] {
            let mut game = game_with_a138(3, true);
            game.public.players[0].supply.set(Good::Wood, 2);
            fish_and_pause(&mut game);
            resolve(&mut game, confirmed);
            let after_first = goods(&game, 0);
            for space in [
                Space::Forest,
                Space::ClayPit,
                Space::DayLaborer,
                Space::ReedBank,
                Space::GrainSeeds,
            ] {
                game.apply(action(space)).unwrap();
            }
            assert_eq!(game.public.round, 2);
            assert_eq!(game.public.active_player, 0);
            // Day Laborer's base two food and the next Fishing pile are the
            // only intervening income for the owner (round 1 has no harvest).
            assert_eq!(
                goods(&game, 0),
                (after_first.0, after_first.1 + 2, after_first.2)
            );
            let fishing = game.public.accumulations[&Space::Fishing];
            assert_eq!(fishing, 1);
            fish_and_pause(&mut game);
            resolve(&mut game, true);
            assert_eq!(
                goods(&game, 0),
                (
                    after_first.0 - 1,
                    after_first.1 + 2 + fishing + 2,
                    after_first.2 + 1
                )
            );
        }
    }
}

/// A071 掘り返しシャベル (Clearing Spade): minor improvement, cost 1 wood,
/// 0 printed points. Anytime free action (V10): move 1 crop from a field with
/// at least 2 crops onto an empty field. The move counts as neither sowing
/// nor harvesting. Wired through the shared V10 free-action engine
/// (`CardEffect::Anytime` / `FreeAction::CardAnytime`), same as C018.
#[cfg(test)]
mod a071_clearing_spade_tests {
    use super::super::*;
    use crate::engine::{AnytimePayload, FreeAction};
    use crate::model::{Config, Crop, Game, Tile};
    use crate::registry::build_default_registry;

    fn a071_set() -> CardSet {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.extend(
            verified_band_a_cards()
                .into_iter()
                .filter(|c| c.id == "A071"),
        );
        set
    }

    fn game_with_a071() -> Game {
        let config = Config {
            players: 2,
            seed: 71,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, a071_set()).expect("game setup");
        // Teleport A071 into player 0's played area.
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != "A071");
        }
        game.cards.undealt.retain(|id| id != "A071");
        game.public.players[0].played_cards.push("A071".to_owned());
        // Player 0 is the active player, so the own-turn window is open.
        game.public.active_player = 0;
        // Cell 2: 2 grain (source), cell 3: empty field (destination),
        // cell 4: 1 vegetable (boundary source).
        game.public.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        game.public.players[0].farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        game.public.players[0].farm[4].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        game
    }

    fn move_crop(from_field: usize, to_field: usize) -> FreeAction {
        FreeAction::CardAnytime {
            card_id: "A071".to_owned(),
            effect_index: 0,
            payload: AnytimePayload::MoveCrop {
                from_field,
                to_field,
            },
        }
    }

    #[test]
    fn a071_definition_matches_the_spec() {
        let set = a071_set();
        let card = set.definition("A071").expect("A071 must be in band a");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(crate::model::Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );

        let [effect] = card.effects.as_slice() else {
            panic!("A071 must have exactly one effect");
        };
        let CardEffect::Anytime(spec) = effect else {
            panic!("A071 effect must be an anytime free action");
        };
        assert_eq!(
            spec.allowed_windows,
            vec![crate::cards::AnytimeWindowKind::OwnTurnBeforeWork]
        );
        assert_eq!(
            spec.frequency,
            crate::cards::AnytimeFrequency::Unlimited
        );
        assert_eq!(
            spec.action,
            crate::cards::AnytimeActionKind::MoveCropBetweenFields {
                min_source_crops: 2
            }
        );

        // Registered in the default registry and the built-in pool, but kept
        // out of the two-player verified preset so preset hashes stay stable.
        let registry = build_default_registry().expect("default registry builds");
        let registered = registry
            .get_by_external("A071")
            .expect("A071 must be reachable through the default registry");
        assert_eq!(registered.to_card_definition(), card.clone());
        assert!(
            !verified_basic_card_set(2)
                .expect("two-player base set")
                .definitions
                .iter()
                .any(|c| c.id == "A071"),
            "A071 must stay out of verified_basic_card_set(2)"
        );

        // Eligible at 2, 3 and 4 players.
        for players in [2usize, 3, 4] {
            assert!(crate::cards::card_set_for_game(players, true)
                .definition("A071")
                .is_some());
        }
    }

    #[test]
    fn a071_move_crop_normal_via_apply_free() {
        let mut game = game_with_a071();
        game.apply_free(0, move_crop(2, 3))
            .expect("A071 move should succeed");
        assert_eq!(
            game.public.players[0].farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1
            }
        );
        assert_eq!(
            game.public.players[0].farm[3].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1
            }
        );
    }

    #[test]
    fn a071_rejects_source_with_one_crop() {
        let mut game = game_with_a071();
        assert!(
            game.apply_free(0, move_crop(4, 3)).is_err(),
            "A071 must reject moving from a field with only 1 crop"
        );
        // The failed move leaves the farm untouched.
        assert_eq!(
            game.public.players[0].farm[4].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1
            }
        );
        assert_eq!(
            game.public.players[0].farm[3].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        );
    }

    #[test]
    fn a071_rejects_non_empty_destination() {
        let mut game = game_with_a071();
        game.apply_free(0, move_crop(2, 3))
            .expect("first move should succeed");
        // Cell 3 now holds 1 grain, so it is no longer an empty destination.
        game.public.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        assert!(
            game.apply_free(0, move_crop(2, 3)).is_err(),
            "A071 must reject a non-empty destination field"
        );
    }

    #[test]
    fn a071_legal_anytime_actions_enumerates_moves() {
        let game = game_with_a071();
        let legal = game.legal_anytime_actions(0);
        assert!(
            legal.contains(&move_crop(2, 3)),
            "legal anytime actions must enumerate the A071 move, got {legal:?}"
        );
        assert!(
            !legal.contains(&move_crop(4, 3)),
            "a field with only 1 crop must not be enumerated as a source"
        );
    }

    #[test]
    fn a071_unlimited_frequency_allows_repeated_moves() {
        let mut game = game_with_a071();
        game.apply_free(0, move_crop(2, 3))
            .expect("first move should succeed");
        // A second empty field appears; unlimited frequency allows another move.
        game.public.players[0].farm[5].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        game.public.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        game.apply_free(0, move_crop(2, 5))
            .expect("second move should succeed under unlimited frequency");
        assert_eq!(
            game.public.players[0].farm[5].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1
            }
        );
    }

    #[test]
    fn a071_window_is_closed_for_the_non_active_player() {
        let mut game = game_with_a071();
        // Give A071 to player 1 as well so only the window (not ownership)
        // can reject the move: the true any-time window is not expressible
        // with the current window model, so only the active player's
        // own-turn window is open (same limitation as C018, Issue #714).
        game.public.players[1].played_cards.push("A071".to_owned());
        game.public.players[1].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        game.public.players[1].farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        assert!(
            game.legal_anytime_actions(1).is_empty(),
            "no anytime action is legal for the non-active player"
        );
        assert!(
            game.apply_free(1, move_crop(2, 3)).is_err(),
            "A071 must reject use by the non-active player"
        );
    }
}
