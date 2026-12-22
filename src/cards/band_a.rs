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
        // five rounds ahead (current round + 5); when that round starts the
        // owner chooses a legal farm cell to plow for free or declines, and
        // the reservation is consumed exactly once either way. Source:
        // agricola.cloudfree.jp ?p=3406 (BGA card page referenced by
        // data/bga-card-specs/A019.json): 「現在のラウンドに5を足し、
        // そのラウンドスペースに畑タイルを1枚置く。そのラウンドのはじめにその畑を
        // 自分の農場に置ける。」 The Unofficial Compendium v4.1 renders the
        // round-start half as "you can plow the field (optional)", so the
        // delivery carries the D091 鋤手 paid-plow reservation shape with
        // food_cost 0: it queues a `PendingKind::RoundSpace` choice (web
        // offer, decline channel, save/resume) instead of the action-less
        // auto-placement B020 鎖状農具 keeps (Issue #2723). The card table of
        // the planning document (wood 1 / rounds=remaining) disagrees with
        // the spec JSON; the spec JSON is the source of truth (recorded human
        // decision, 2026-11-30).
        CardDefinition {
            use_limit: None,
            id: "A019".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::Offsets(vec![5]),
                    action: Some(crate::model::RoundSpaceAction::Plow { food_cost: 0 }),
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
        // A010 板張りの小屋 (Wooden Shed): minor improvement, cost wood 2 +
        // reed 1, 0 points, prerequisite 「まだ木の家」 (`HouseIs(Wood)`; the
        // base ledger prerequisite column is the authoritative transcription,
        // the same A044/A052 precedent for the spec JSON's empty
        // play.prerequisites gap the housing-vocabulary audit recorded as
        // D-1 §4.4/U-9). The printed body is two permanent passives plus a
        // play-channel restriction:
        // - the card itself houses 1 person — the D-4 `CardHousingLatch`
        //   mechanism (+1 on `Player::card_housing_latches`, counted by
        //   `Player::housing_capacity` without changing `rooms()` or room
        //   scoring);
        // - the owner may no longer renovate — the D-1 `ForbidRenovation`
        //   rule at the shared renovation gate (room building stays allowed;
        //   the same rule B033 暖炉 uses);
        // - 「大きい進歩」アクションでだけ出せる — the play-channel restriction
        //   rides `CardRequirement::PlayViaMajorImprovementOnly`, enforced at
        //   the play dispatcher's Replace phase, which knows the space the
        //   play resolved on. The pre-payment card-play validator defers
        //   (documented on the variant); card-GRANTED improvement actions
        //   (`played_on_space = None`) stay playable.
        // Spec: data/bga-card-specs/A010.json, tests:
        // data/bga-card-tests/A010.json, wiki: agricola.cloudfree.jp/?p=3415.
        // Official/OSS consultation (same method as the split-1/2 housing
        // contract, tests/a010_housing_renovation_contract.rs):
        // - 2016 Lookout official rule book
        //   (https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf):
        //   rooms = family capacity and renovation is all-or-nothing —
        //   adopted (the latch keeps capacity board-derived and `ForbidRenovation`
        //   stays at the single shared renovation gate).
        // - BGG rules thread #2848763
        //   (https://boardgamegeek.com/thread/2848763/question-about-major-improvement-action-space-and):
        //   the printed restriction reads on the "Major Improvement" ACTION,
        //   not on the physical action space, so a granted improvement action
        //   also qualifies — adopted as the `played_on_space = None`
        //   (card-granted) reading.
        // - Fan implementations github.com/titanxxh/open-agricola and
        //   github.com/e2crawfo/agricola (cross-check only, NOT
        //   authoritative): both derive housing capacity from the player
        //   board rather than per-card latches. Same separation as this
        //   repo's split-1/2 model; not adopted: their hand-coded per-card
        //   play-channel checks (this repo keeps the restriction declarative
        //   on the card definition so `CardSet::content_hash` covers it).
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
        },
        // A168 動物訓練士 (Animal Teacher): 4-player occupation, no cost, 0 points.
        // After using Lessons (including 3–4p ExtraLessons), optionally buy
        // 1 sheep/wild boar/cattle for 0/1/2 food. Does not trigger on the
        // action that plays A168 itself.
        CardDefinition {
            use_limit: None,
            id: "A168".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterWorkerOptionalBuyAnimalFromTable {
                    space: Space::Lessons,
                    sheep_food: 0,
                    boar_food: 1,
                    cattle_food: 2,
                },
            ],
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
        // A035 Swimming Class (水泳教室): 「各ラウンドの帰宅フェイズに累積
        // スペース「漁」の人物を戻したら、同時に戻した新生児1人につきボーナス
        // 2点を得る。」 At each round's returning-home phase, when the persons
        // at the accumulation space 「漁」 (Fishing) are returned home, the
        // owner gains 2 bonus points per newborn (新生児) returned
        // simultaneously with them. The "simultaneously returned" count is
        // the placement.newborn@1 attribution of the owner's Fishing
        // placements that round. BGA spec: minor_improvement, cost food×1,
        // no play prerequisite (the older ledger note 職業2 is not in the BGA
        // spec, and BGA wins on source conflicts; see the prerequisites table
        // in scripts/build_bga_card_specs.py), 0 printed points, post-play to
        // the played area. Contract cases: `A035-normal` (two newborns on 漁
        // grant 4 bonus points), `A035-not-triggered`.
        CardDefinition {
            use_limit: None,
            id: "A035".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 1)],
            points: 0,
            effects: vec![CardEffect::ReturningHomeGainPointsPerNewbornFromSpace {
                space: Space::Fishing,
                points_per_newborn: 2,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
    ]
}

#[cfg(test)]
#[path = "band_a_tests.rs"]
mod band_a_tests;
