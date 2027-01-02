//! End-of-game bonus scoring and cross-player comparative bonus calculation.
//! Split from `src/cards/mod.rs` (Issue #2113) with no behavior changes.

use super::*;
use crate::score::ScoringInput;

/// Compute bonus vegetables gained at end scoring (e.g. B133 村の農婦).
pub(crate) fn end_scoring_bonus_vegetables(set: &CardSet, player: &Player) -> u32 {
    end_scoring_bonus_vegetables_from(&set.definitions, player)
}

fn end_scoring_bonus_vegetables_from(definitions: &[CardDefinition], player: &Player) -> u32 {
    let definition = |id: &str| definitions.iter().find(|card| card.id == id);
    let mut bonus = 0u32;
    for cid in &player.played_cards {
        if let Some(def) = definition(cid) {
            for eff in &def.effects {
                if matches!(eff, CardEffect::EndScoringGainVegetablesByCardSets) {
                    let dual = player
                        .played_cards
                        .iter()
                        .filter(|id| {
                            crate::multi_role_card_ops::counts_as_major_improvement(definitions, id)
                        })
                        .count() as u32;
                    let majors = player.improvements.len() as u32;
                    // A dual minor+major improvement (D060) also occupies the
                    // minor side here, so it is never missing from `minors`
                    // while being present in `dual`.
                    let minors = player
                        .played_cards
                        .iter()
                        .filter(|id| {
                            definition(id).is_some_and(|d| d.kind == CardKind::MinorImprovement)
                                || crate::multi_role_card_ops::card_roles(definitions, id)
                                    .is_some_and(|set| {
                                        set.roles.contains(
                                            &crate::multi_role_card_ops::CardRole::MinorImprovement,
                                        )
                                    })
                        })
                        .count() as u32;
                    let occs = player
                        .played_cards
                        .iter()
                        .filter(|id| definition(id).is_some_and(|d| d.kind == CardKind::Occupation))
                        .count() as u32;
                    // A dual minor+major improvement (D060) picks one role for
                    // this one check, so take the better of the two readings
                    // instead of counting it in both halves.
                    let as_minor = majors.min(minors).min(occs);
                    let as_major = (majors + dual).min(minors.saturating_sub(dual)).min(occs);
                    bonus = bonus.saturating_add(as_minor.max(as_major));
                }
            }
        }
    }
    bonus
}

/// Calculated at read time from public played cards; it is never added to the
/// immutable printed-points counter and therefore cannot be counted twice.
pub fn end_game_bonus(set: &CardSet, input: ScoringInput<'_>) -> i32 {
    end_game_bonus_for_definitions(&set.definitions, input)
}

/// Points carried by an all-player end-game rule (used by the effect
/// resource-amount sanity check).
pub(super) fn all_player_end_game_bonus_points(rule: AllPlayerScoreBonusRule) -> i32 {
    match rule {
        AllPlayerScoreBonusRule::MostPastures(points) => points,
        AllPlayerScoreBonusRule::MostFieldVegetables(points) => points,
        AllPlayerScoreBonusRule::MostFencedStables(points) => points,
        AllPlayerScoreBonusRule::MostPastureCapacity(points) => points,
        AllPlayerScoreBonusRule::MostRooms(points) => points,
        // A136 監督官: the highest reached tier (1/2/3+ of each building
        // resource -> 1/3/5 points) bounds the effect sanity check.
        AllPlayerScoreBonusRule::AllBuildingResourcesThresholds => 5,
        AllPlayerScoreBonusRule::AllAnimalThresholds => 5,
    }
}

/// Shared helper for comparative "each player with the most X gets `points`"
/// all-player end-game bonuses. When `require_positive` is `true`, a maximum of
/// 0 awards nothing; when `false`, all players tied at 0 receive `points`.
fn award_most_metric<F>(
    players: &[Player],
    points: i32,
    require_positive: bool,
    metric: F,
) -> Vec<i32>
where
    F: Fn(&Player) -> u32,
{
    let metrics: Vec<u32> = players.iter().map(metric).collect();
    let zero_policy = if require_positive {
        crate::bureaucrat_scoring_ops::ZeroPolicy::RequirePositive
    } else {
        crate::bureaucrat_scoring_ops::ZeroPolicy::AllowZero
    };
    crate::bureaucrat_scoring_ops::evaluate_all_player_bonus(
        crate::bureaucrat_scoring_ops::AllPlayerBonusRule::MostComparison {
            bonus_vp: points,
            tie_policy: crate::bureaucrat_scoring_ops::TiePolicy::AllTiedWinners,
            zero_policy,
        },
        &metrics,
    )
}

/// Number of A136-style end-game resource threshold effects in play.
pub(crate) fn building_resources_threshold_rule_count(set: &CardSet, players: &[Player]) -> i64 {
    players
        .iter()
        .flat_map(|p| &p.played_cards)
        .filter_map(|id| set.definition(id))
        .flat_map(|card| &card.effects)
        .filter(|effect| {
            matches!(
                effect,
                CardEffect::AllPlayerEndGameBonus {
                    rule: AllPlayerScoreBonusRule::AllBuildingResourcesThresholds
                }
            )
        })
        .count() as i64
}

/// A136 scores only the building resources left after the chosen craft payments.
pub(crate) fn building_resources_threshold_bonus(supply: &crate::model::Supply) -> i32 {
    match supply
        .wood
        .min(supply.clay)
        .min(supply.reed)
        .min(supply.stone)
    {
        0 => 0,
        1 => 1,
        2 => 3,
        _ => 5,
    }
}

/// E124 deducts a point for each wood or stone remaining at scoring.
pub(crate) fn wood_stone_supply_penalty(supply: &crate::model::Supply) -> i32 {
    -i32::try_from(supply.wood.saturating_add(supply.stone)).unwrap_or(i32::MAX)
}

/// Number of `C133` Soldier (兵士) end-game effects the player has in play
/// (at most one copy of the occupation, but the count keeps the helper
/// total-agnostic for shared pool arithmetic).
fn soldier_effect_count(player: &Player, definitions: &[CardDefinition]) -> usize {
    let definition = |id: &String| definitions.iter().find(|card| &card.id == id);
    player
        .played_cards
        .iter()
        .filter_map(definition)
        .flat_map(|card| card.effects.iter())
        .filter(|effect| {
            matches!(
                effect,
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::StoneWoodPairExclusive
                }
            )
        })
        .count()
}

/// The scoring pool visible to sources OTHER than `C133` Soldier (兵士) after
/// the soldier spends its automatic `[1 stone + 1 wood]` pairs.
///
/// C133's exclusivity rule (「このカードでボーナス点にした資材では追加の得点を
/// 得られない」) removes the paired stone and wood from every further positive
/// scoring read — concretely A136 監督官's all-building-resources tiers —
/// while the resources themselves stay in the player's stock, so E124's
/// per-wood/per-stone penalty still applies to them (BGA developer answer
/// #101927, docs/rule-decisions.md). `soldier_rules` is the owner's count of
/// C133 effects; any positive count spends `min(stone, wood)` once (further
/// copies would find no pairs left).
pub(crate) fn supply_after_soldier_pairs(
    supply: &crate::model::Supply,
    soldier_rules: usize,
) -> crate::model::Supply {
    let mut pool = supply.clone();
    if soldier_rules > 0 {
        let pairs = crate::scoring_and_pair_ops::available_stone_wood_pairs(&pool);
        pool.stone = pool.stone.saturating_sub(pairs);
        pool.wood = pool.wood.saturating_sub(pairs);
    }
    pool
}

/// Compute per-player end-game bonuses from all `CardEffect::AllPlayerEndGameBonus`
/// cards played by ANY player in `players` (owner and opponents alike). Each
/// in-play card's rule is evaluated independently and summed.
pub fn all_player_end_game_bonuses(set: &CardSet, players: &[Player]) -> Vec<i32> {
    all_player_end_game_bonuses_for_definitions(&set.definitions, players)
}

/// Same computation as [`all_player_end_game_bonuses`] over a borrowed
/// definition slice.
pub fn all_player_end_game_bonuses_for_definitions(
    definitions: &[CardDefinition],
    players: &[Player],
) -> Vec<i32> {
    let mut totals = vec![0i32; players.len()];
    if players.is_empty() {
        return totals;
    }
    for owner in players {
        for card_id in &owner.played_cards {
            let Some(card) = definitions.iter().find(|c| c.id == *card_id) else {
                continue;
            };
            for effect in &card.effects {
                let CardEffect::AllPlayerEndGameBonus { rule } = effect else {
                    continue;
                };
                let delta: Vec<i32> = match *rule {
                    AllPlayerScoreBonusRule::MostPastures(points) => {
                        award_most_metric(players, points, false, |p| p.pastures.len() as u32)
                    }
                    // D135 園芸事務長: vegetables standing on fields only.
                    // `total_crop` sums supply + farm-field tokens + card-held
                    // field tokens, so subtracting the supply leaves exactly
                    // the planted vegetables ("野菜が畑の上にある" in the
                    // printed body; supply vegetables never count).
                    AllPlayerScoreBonusRule::MostFieldVegetables(points) => {
                        award_most_metric(players, points, false, |p| {
                            p.total_crop(Crop::Vegetable)
                                .saturating_sub(p.supply.vegetable)
                        })
                    }
                    // D136 家畜活動家: farm cells with a stable standing on a
                    // pasture tile (same definition as the `fenced_stables`
                    // scoring category in src/score.rs).
                    AllPlayerScoreBonusRule::MostFencedStables(points) => {
                        award_most_metric(players, points, false, |p| {
                            p.farm
                                .iter()
                                .filter(|cell| {
                                    cell.stable && matches!(cell.tile, Tile::Pasture { .. })
                                })
                                .count() as u32
                        })
                    }
                    // C136 牧場長: the capacity of ONE fenced pasture per
                    // `best_single_pasture_capacity` (stables doubling it),
                    // never the sum over the player's pastures. Every seat is
                    // compared, holder or not; a table without any fenced
                    // pasture has no "pasture of highest capacity", so
                    // `require_positive` awards nothing.
                    AllPlayerScoreBonusRule::MostPastureCapacity(points) => {
                        award_most_metric(players, points, true, best_single_pasture_capacity)
                    }
                    // B136 執事: the printed body reads 「部屋が一番多いプレイヤーは
                    // 全員」 — every player tied for the most Room tiles scores,
                    // holder or not. `rooms()` counts only the farm's Room tiles
                    // (the same metric as the standard rooms scoring category).
                    AllPlayerScoreBonusRule::MostRooms(points) => {
                        award_most_metric(players, points, false, |p| p.rooms() as u32)
                    }
                    AllPlayerScoreBonusRule::AllBuildingResourcesThresholds => players
                        .iter()
                        .map(|p| {
                            // C133 兵士 exclusivity: A136 tiers read the pool
                            // after the soldier's automatic stone+wood pairs
                            // are spent (C133's scored resources cannot score
                            // additional points elsewhere).
                            let soldier_rules = soldier_effect_count(p, definitions);
                            building_resources_threshold_bonus(&supply_after_soldier_pairs(
                                &p.supply,
                                soldier_rules,
                            ))
                        })
                        .collect(),
                    AllPlayerScoreBonusRule::AllAnimalThresholds => players
                        .iter()
                        .map(|p| {
                            let min_count = [Animal::Sheep, Animal::Boar, Animal::Cattle]
                                .iter()
                                .map(|animal| p.animal_count(*animal))
                                .min()
                                .unwrap_or(0);
                            match min_count {
                                0..=1 => 0,
                                2 => 1,
                                3 => 3,
                                _ => 5,
                            }
                        })
                        .collect(),
                };
                for (slot, add) in totals.iter_mut().zip(delta) {
                    *slot += add;
                }
            }
        }
    }
    totals
}

/// Same computation as [`end_game_bonus`] over a borrowed definition slice.
///
/// The evaluation hot path owns only `Observation::card_definitions`, and
/// rebuilding a `CardSet` there would clone every definition once per candidate
/// action. This entry point keeps the lookup borrowed so search cost does not
/// scale with the size of the card pool.
pub fn end_game_bonus_for_definitions(
    definitions: &[CardDefinition],
    input: ScoringInput<'_>,
) -> i32 {
    let player = input.player();
    let definition = |id: &String| definitions.iter().find(|card| &card.id == id);
    let base: i32 = player
        .played_cards
        .iter()
        .filter_map(definition)
        .flat_map(|card| card.effects.iter().map(move |effect| (card, effect)))
        .map(|(card, effect)| match effect {
            CardEffect::EndGameBonus { rule } => match rule {
                ScoreBonusRule::PastureArea => {
                    let squares = player.pastures.iter().map(|p| p.cells.len()).sum::<usize>();
                    [6, 7, 8, 10].iter().filter(|&&n| squares >= n).count() as i32
                }
                ScoreBonusRule::HouseMaterial => match player.house {
                    House::Wood => 3,
                    House::Clay => 2,
                    House::Stone => 0,
                },
                ScoreBonusRule::UnfencedStables => player
                    .farm
                    .iter()
                    .filter(|cell| cell.stable && !matches!(cell.tile, Tile::Pasture { .. }))
                    .count() as i32,
                ScoreBonusRule::UniqueSingleAnimalStables => {
                    [Animal::Sheep, Animal::Boar, Animal::Cattle]
                        .into_iter()
                        .filter(|&species| {
                            player
                                .farm
                                .iter()
                                .filter(|cell| {
                                    cell.stable
                                        && matches!(cell.tile, Tile::Empty)
                                        && cell.stable_animal == Some(species)
                                        && cell.stable_extra == 0
                                })
                                .count()
                                == 1
                        })
                        .count() as i32
                }
                ScoreBonusRule::ImprovementCount => {
                    let minor = player
                        .played_cards
                        .iter()
                        .filter(|id| {
                            definition(id)
                                .is_some_and(|card| card.kind == CardKind::MinorImprovement)
                        })
                        .count();
                    let total = minor + player.improvements.len();
                    match total {
                        0..=4 => 0,
                        5 => 2,
                        6 => 3,
                        7 => 4,
                        8 => 5,
                        9 => 7,
                        _ => 9,
                    }
                }
                ScoreBonusRule::SparePastureCapacity => player
                    .pastures
                    .iter()
                    .filter(|pasture| {
                        pasture.quantity > 0
                            && player
                                .pasture_capacity(pasture)
                                .saturating_sub(pasture.quantity)
                                >= 3
                    })
                    .count() as i32,
                ScoreBonusRule::LaterOccupations => {
                    let tutor = player.played_cards.iter().position(|id| {
                        definition(id).is_some_and(|card| {
                            card.effects.iter().any(|effect| {
                                matches!(
                                    effect,
                                    CardEffect::EndGameBonus {
                                        rule: ScoreBonusRule::LaterOccupations
                                    }
                                )
                            })
                        })
                    });
                    tutor.map_or(0, |index| {
                        player.played_cards[index + 1..]
                            .iter()
                            .filter(|id| {
                                definition(id).is_some_and(|card| card.kind == CardKind::Occupation)
                            })
                            .count() as i32
                    })
                }
                ScoreBonusRule::CategoriesAtMaxFour => {
                    let categories = &crate::score::score(player).categories;
                    // B133 receives vegetables before scoring, including D100's
                    // count of categories at their four-point maximum.
                    let vegetables = player
                        .total_crop(Crop::Vegetable)
                        .saturating_add(end_scoring_bonus_vegetables_from(definitions, player));
                    [
                        "fields",
                        "pastures",
                        "grain",
                        "sheep",
                        "boar",
                        "cattle",
                        "fenced_stables",
                    ]
                    .iter()
                    .filter(|name| categories.get(**name).copied().unwrap_or(0) >= 4)
                    .count() as i32
                        + i32::from(vegetables >= 4)
                }
                ScoreBonusRule::LargePastures => (player
                    .pastures
                    .iter()
                    .filter(|pasture| pasture.cells.len() >= 3)
                    .count() as i32)
                    .saturating_mul(2),
                ScoreBonusRule::MajorImprovementsCappedByUnusedSpaces => {
                    crate::multi_role_card_ops::major_improvement_count(definitions, player)
                        .min(unused_scoring_spaces(player) as u32) as i32
                }
                ScoreBonusRule::CookingImprovements => player
                    .improvements
                    .iter()
                    .filter(|improvement| improvement.is_cooking())
                    .count() as i32,
                ScoreBonusRule::CumulativeSpaceCards => {
                    // B100: 1 point per card played after this one whose text
                    // contains 「累積スペース」 (static tag list).
                    let clutterer = player.played_cards.iter().position(|id| {
                        definition(id).is_some_and(|card| {
                            card.effects.iter().any(|effect| {
                                matches!(
                                    effect,
                                    CardEffect::EndGameBonus {
                                        rule: ScoreBonusRule::CumulativeSpaceCards
                                    }
                                )
                            })
                        })
                    });
                    clutterer.map_or(0, |index| {
                        player.played_cards[index + 1..]
                            .iter()
                            .filter(|id| CUMULATIVE_SPACE_CARDS.contains(&id.as_str()))
                            .count() as i32
                    })
                }
                ScoreBonusRule::PerimeterFenceSubstitutions => {
                    player.perimeter_fence_wood_substitutions as i32
                }
                ScoreBonusRule::StoneHouseRoomsWithWood => {
                    if player.house == House::Stone {
                        player
                            .farm
                            .iter()
                            .filter(|cell| matches!(cell.tile, Tile::Room) && cell.wood_on_room > 0)
                            .count() as i32
                    } else {
                        0
                    }
                }
                ScoreBonusRule::SheepLimitAndNeverCooked => {
                    let gained = player.sheep_gained_excluding_breeding;
                    let cooked = player.sheep_converted_to_food;
                    if gained <= 2 && !cooked {
                        3
                    } else {
                        0
                    }
                }
                ScoreBonusRule::MinusPerHandCard => {
                    -i32::try_from(input.hand_len()).expect("hand length fits in i32")
                }
                ScoreBonusRule::FieldsGoodsBeforeFinalHarvest(threshold) => {
                    // Snapshot taken at end of final harvest field phase; if missing, treat as 0.
                    let goods = player.field_goods_before_final_harvest.unwrap_or(0);
                    if goods >= *threshold {
                        2
                    } else {
                        0
                    }
                }
                ScoreBonusRule::StoneRoomsExceedPeople | ScoreBonusRule::StoneRooms => {
                    // Arbitrated exclusively after the per-card sum via `stone_house_bonus_ops`.
                    0
                }
                ScoreBonusRule::RoomsExceedPeoplePlayedByRound11 => {
                    // C100 使用人頭 (Butler): both conditions are evaluated on
                    // the final state. This is an independent bonus, not one of
                    // the exclusive stone-house bonuses arbitrated below.
                    if crate::bonus_scoring_ops::was_card_played_by_round(player, "C100", 11)
                        && player.rooms() > usize::from(player.family)
                    {
                        4
                    } else {
                        0
                    }
                }
                ScoreBonusRule::FarmyardAllUsed => {
                    if farmyard_all_used(player) {
                        2
                    } else {
                        0
                    }
                }
                ScoreBonusRule::ExactFamilyMembers => match player.family {
                    4 => 2,
                    3 => 3,
                    2 => 5,
                    _ => 0,
                },
                ScoreBonusRule::MajorImprovementsBottomRowThresholds => {
                    // Bottom row only (Joinery/Pottery/Basketry), never the
                    // total major-improvement count.
                    match major_improvements_bottom_row(player) {
                        3 => 2,
                        4 => 5,
                        n if n >= 5 => 8,
                        _ => 0,
                    }
                }
                ScoreBonusRule::LivestockThresholds(threshold) => {
                    // D035: 1 point per `threshold` own livestock of any
                    // species (sheep, boar, cattle).
                    let livestock = player
                        .animal_count(Animal::Sheep)
                        .saturating_add(player.animal_count(Animal::Boar))
                        .saturating_add(player.animal_count(Animal::Cattle));
                    livestock.saturating_div(*threshold) as i32
                }
                ScoreBonusRule::MajorImprovementsLowestDoubledThresholds => {
                    // B153 寮長 (Housemaster): the lowest single score is
                    // doubled (exactly one, even when the lowest score is
                    // tied), then each of the thresholds 5/7/9/11 pays its
                    // point once, so the bonus is the count of thresholds
                    // met (1/2/3/4). No major improvement -> nothing to
                    // double and a total of 0 -> no bonus.
                    let mut scores: Vec<i32> = player
                        .improvements
                        .iter()
                        .map(|improvement| improvement.points())
                        .collect();
                    if let Some(lowest) = scores.iter_mut().min() {
                        *lowest *= 2;
                    }
                    let total: i32 = scores.iter().sum();
                    [5, 7, 9, 11].iter().filter(|&&t| total >= t).count() as i32
                }
                ScoreBonusRule::ColumnsWithRoom => {
                    // The farmyard is a 5-column x 3-row grid (see
                    // `model::neighbors`), so column c holds the cells c, c + 5
                    // and c + 10. A column scores once when it carries at least
                    // one room, no matter how many rooms stand in it.
                    const COLUMNS: usize = 5;
                    (0..COLUMNS)
                        .filter(|&column| {
                            player
                                .farm
                                .iter()
                                .skip(column)
                                .step_by(COLUMNS)
                                .any(|cell| matches!(cell.tile, Tile::Room))
                        })
                        .count() as i32
                }
                ScoreBonusRule::AllAnimalThresholds => {
                    // A135 家畜官 (Animal Reeve): at scoring, if the owner has at least
                    // 2 of EACH animal type (sheep, boar, cattle), gain 1 point; at least 3
                    // of each, gain 3 points; at least 4 of each, gain 5 points. Only the
                    // lowest reached threshold scores (not cumulative).
                    let sheep = player.animal_count(Animal::Sheep);
                    let boar = player.animal_count(Animal::Boar);
                    let cattle = player.animal_count(Animal::Cattle);
                    let min_count = sheep.min(boar).min(cattle);
                    match min_count {
                        0..=1 => 0,
                        2 => 1,
                        3 => 3,
                        _ => 5,
                    }
                }
                ScoreBonusRule::FullPastures => player
                    .pastures
                    .iter()
                    .filter(|pasture| {
                        let capacity = player.pasture_capacity(pasture);
                        capacity > 0 && pasture.quantity == capacity
                    })
                    .count() as i32,
                ScoreBonusRule::VegetablesFifthSixth => {
                    // C059: the 5th and 6th vegetable each score 1 point. The
                    // count matches the ordinary vegetable category: supply,
                    // farm fields and card fields, plus the vegetables B133
                    // grants before scoring.
                    let vegetables = player
                        .total_crop(Crop::Vegetable)
                        .saturating_add(end_scoring_bonus_vegetables_from(definitions, player));
                    vegetables.saturating_sub(4).min(2) as i32
                }
                // Only standings have all seats available; do not also score locally.
                ScoreBonusRule::MostTotalVegetables | ScoreBonusRule::SoleFivePeople => 0,
                // E154 needs the other seats' houses; only the cross-player
                // pass in `compute_cross_player_end_game_bonuses` scores it.
                ScoreBonusRule::StoneHouseWoodClayOpponents => 0,
                ScoreBonusRule::NoNegativePoints => {
                    // C135 村長: at end-game scoring, 3 bonus points to all players
                    // who have never had negative points. This is computed
                    // cross-player when all player states are available.
                    // Currently 0 as this hand-less function only accesses
                    // the owner's state; cross-player scoring is pending.
                    0
                }
                ScoreBonusRule::HighestAnimalCapacity => {
                    // Former C136 牧場長 (Ranch Provost) marker; kept for
                    // saved-game deserialization but no card uses it any more
                    // (the rule moved to
                    // `AllPlayerScoreBonusRule::MostPastureCapacity`). A
                    // single-farm projection cannot compare tables anyway.
                    0
                }
                ScoreBonusRule::CattlePerTwo => (player.animal_count(Animal::Cattle) / 2) as i32,
                ScoreBonusRule::SheepPerThree => (player.animal_count(Animal::Sheep) / 3) as i32,
                ScoreBonusRule::NoCattle => {
                    crate::d_harvest_and_fence_ops::cattle_skull_bonus_points(
                        player.animal_count(Animal::Cattle),
                    ) as i32
                }
                ScoreBonusRule::WoodStoneSupplyPenalty => wood_stone_supply_penalty(&player.supply),
                ScoreBonusRule::UnusedSpaceExemption => {
                    // D132 隠れ農夫 (Hide Farmer): the exemption is not a
                    // `card_bonus`. The owner's committed payment record
                    // (`Player::unused_space_food_exemptions`) reduces the
                    // cardless `unused` category inside `score::score`
                    // itself, so C135 村長's zero-negative-points test sees
                    // the same exempted state the ordinary score reports.
                    0
                }
                ScoreBonusRule::GardenDesignerEmptyFieldFood => {
                    // C099 ガーデンデザイナー (Garden Designer): the
                    // start-of-scoring food placement is committed once at
                    // the round-14 EndOfHarvest decision
                    // (`apply_empty_field_food_placement` spends the food and
                    // adds the earned points to `Player::bonus_points`, which
                    // the cardless `score::score` already totals). The placed
                    // amounts on `Player::garden_designer_food_on_fields`
                    // make those fields count as planted, so they drop out
                    // of `empty_field_indices` (C033 緑化計画). Scoring 0 here
                    // keeps re-aggregation from paying the placed fields a
                    // second time.
                    0
                }
                ScoreBonusRule::OffsetNegativePoints => {
                    let printed_points = player
                        .played_cards
                        .iter()
                        .filter_map(definition)
                        .map(|card| card.points);
                    let hand_card_penalties = player
                        .played_cards
                        .iter()
                        .filter_map(definition)
                        .flat_map(|card| &card.effects)
                        .filter(|effect| {
                            matches!(
                                effect,
                                CardEffect::EndGameBonus {
                                    rule: ScoreBonusRule::MinusPerHandCard
                                }
                            )
                        })
                        .count()
                        .saturating_mul(input.hand_len());
                    crate::score::writing_chamber_bonus(
                        player,
                        printed_points,
                        end_scoring_bonus_vegetables_from(definitions, player) > 0,
                        hand_card_penalties,
                    )
                }
                ScoreBonusRule::UnusedAdjacentToStoneHouse => {
                    if matches!(player.house, House::Stone) {
                        let adjacent_unused = player
                            .farm
                            .iter()
                            .enumerate()
                            .filter(|(idx, cell)| {
                                matches!(cell.tile, Tile::Empty)
                                    && !cell.stable
                                    && crate::model::neighbors(*idx)
                                        .into_iter()
                                        .any(|n| matches!(player.farm[n].tile, Tile::Room))
                            })
                            .count();
                        (adjacent_unused as i32) * 2
                    } else {
                        0
                    }
                }
                ScoreBonusRule::EmptyFieldsTiered => {
                    // C033 緑化計画 (Greening Plan): 2/4/5/6+ empty plowed
                    // fields score 1/2/3/5 bonus points. An empty field is a
                    // plowed farm cell with no crop planted — exactly the
                    // state the engine leaves after plowing and after each
                    // harvest — read through the shared
                    // `bonus_scoring_ops::empty_field_indices` helper.
                    crate::end_scoring_c031_c033_ops::greening_plan_bonus_points(
                        crate::bonus_scoring_ops::empty_field_indices(player).len() as u32,
                    ) as i32
                }
                ScoreBonusRule::FamilyWorthTwoInsteadOfThree => {
                    // E159 老いた守銭奴 (Old Miser): family members score 2
                    // points each instead of 3. The `-family` delta lands in
                    // `card_bonus`; it is never a negative-points category,
                    // so C135's zero-negative-points test is unaffected.
                    -(player.family as i32)
                }
                ScoreBonusRule::UnusedFarmAdjacentPair => {
                    // B031 製陶所の敷地: +2 when at least two unused
                    // farmyard spaces share an edge. "Unused" is the
                    // `farmyard_all_used` complement (`Tile::Empty` without
                    // a stable) and adjacency is the orthogonal farmyard
                    // neighbourhood, both read through the shared
                    // `farm_geometry::has_adjacent_unused_pair` helper. The
                    // ordinary unused-space penalty is untouched; this arm
                    // only adds the printed 2 points.
                    if crate::farm_geometry::has_adjacent_unused_pair(player) {
                        2
                    } else {
                        0
                    }
                }
                ScoreBonusRule::StoneWoodPairExclusive => {
                    // C133 兵士 (Soldier): 1 point per `[1 stone + 1 wood]`
                    // pair in the live final supply. The pairing is automatic,
                    // so every available pair scores. The pairs are spent from
                    // the shared scoring pool only — the resources stay in the
                    // stock (E124's penalty still sees them, BGA developer
                    // answer #101927) and other positive scoring reads the
                    // post-pair pool via `supply_after_soldier_pairs`.
                    i32::try_from(crate::scoring_and_pair_ops::available_stone_wood_pairs(
                        &player.supply,
                    ))
                    .unwrap_or(i32::MAX)
                }
                ScoreBonusRule::GrainVegetablePairsHalfPoint => {
                    // D031 貯蔵部屋 (Storeroom): 0.5pt (rounded up) per
                    // complete grain+vegetable pair across stock and fields.
                    // The pair count and ceiling arithmetic live in the B6
                    // scoring foundation (`player_targeting`) so the formula
                    // stays testable next to the other V06 helpers. B133's
                    // vegetables arrive before scoring, so they pair up too,
                    // as they already count for C059 and D100.
                    crate::player_targeting::storeroom_grain_vegetable_pair_bonus(
                        player,
                        end_scoring_bonus_vegetables_from(definitions, player),
                    )
                }
                ScoreBonusRule::CattleOnFarmSpaceWithCattle => {
                    // C134 牛の王子 (Prince of the Ox): at scoring, 1 bonus
                    // point per farm space (including rooms) that has at least
                    // 1 cattle. Cattle live in fenced pastures (one pasture
                    // counts once regardless of its size) or in a stable.
                    let mut pastured_cells = std::collections::BTreeSet::new();
                    let mut pastured = 0i32;
                    for pasture in &player.pastures {
                        if pasture.animal == Some(Animal::Cattle) && pasture.quantity > 0 {
                            pastured += 1;
                            pastured_cells.extend(pasture.cells.iter().copied());
                        }
                    }
                    let stabled = player
                        .farm
                        .iter()
                        .enumerate()
                        .filter(|(index, cell)| {
                            cell.stable_animal == Some(Animal::Cattle)
                                && !pastured_cells.contains(index)
                        })
                        .count() as i32;
                    pastured + stabled
                }
            },
            CardEffect::EndGameScoreFromCard {
                good,
                exclude_counts,
                points_per,
            } => {
                // E038 skips ordinal tokens 1/4/7/10. The public reserve
                // is separate from personal supply and event-time points.
                let count = input.card_counter(&card.id, *good);
                let excluded = exclude_counts
                    .iter()
                    .filter(|&&position| position > 0 && position <= count)
                    .count() as u32;
                count.saturating_sub(excluded).saturating_mul(*points_per) as i32
            }
            _ => 0,
        })
        .sum();

    let mut owned_stone_cards = Vec::new();
    for card in player.played_cards.iter().filter_map(definition) {
        for effect in &card.effects {
            if let CardEffect::EndGameBonus { rule } = effect {
                match rule {
                    ScoreBonusRule::StoneRooms => {
                        owned_stone_cards.push(
                            crate::stone_house_bonus_ops::StoneHouseBonusCard::C030HalfTimberedHouse,
                        );
                    }
                    ScoreBonusRule::StoneRoomsExceedPeople => {
                        owned_stone_cards.push(
                            crate::stone_house_bonus_ops::StoneHouseBonusCard::D034LuxuriousHostel,
                        );
                    }
                    _ => {}
                }
            }
        }
    }
    let stone_house_bonus = if owned_stone_cards.is_empty() {
        0
    } else {
        let ctx = crate::stone_house_bonus_ops::StoneHouseScoringContext {
            is_stone_house: matches!(player.house, House::Stone),
            room_count: player.rooms() as u32,
            family_members: u32::from(player.family),
        };
        crate::stone_house_bonus_ops::resolve_stone_house_bonus(
            &owned_stone_cards,
            ctx,
            crate::stone_house_bonus_ops::StoneHouseBonusPolicy::MaxScore,
        )
        .map(|res| res.bonus_points)
        .unwrap_or(0)
    };

    base + stone_house_bonus
}

/// C135 qualification on the effective scoring state.
///
/// `player` is expected to include start-of-scoring gains (notably B133's
/// vegetables). A player is disqualified by any negative base category,
/// begging-card penalty, negative printed card value, or active owner-scoped
/// negative card bonus. Positive points never cancel one of those negative
/// components for this predicate. A family-value replacement such as E159 is
/// not itself a negative point.
fn player_has_no_negative_points(definitions: &[CardDefinition], input: ScoringInput<'_>) -> bool {
    let player = input.player();
    if crate::score::score(player)
        .categories
        .values()
        .any(|&points| points < 0)
    {
        return false;
    }

    let definition = |id: &String| definitions.iter().find(|card| &card.id == id);
    if player
        .played_cards
        .iter()
        .filter_map(definition)
        .any(|card| card.points < 0)
    {
        return false;
    }

    // C035's hand-card penalty is the currently implemented owner-scoped
    // negative end-game bonus. Check the component itself so a positive bonus
    // from another card cannot conceal it in the summed `card_bonus` value.
    !player
        .played_cards
        .iter()
        .filter_map(definition)
        .flat_map(|card| card.effects.iter())
        .any(|effect| {
            matches!(
                effect,
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::MinusPerHandCard
                }
            ) && input.hand_len() > 0
        })
}

fn player_holds_end_game_bonus(
    player: &Player,
    definitions: &[CardDefinition],
    rule: ScoreBonusRule,
) -> bool {
    player.played_cards.iter().any(|card_id| {
        definitions.iter().any(|def| {
            &def.id == card_id && def.effects.contains(&CardEffect::EndGameBonus { rule })
        })
    })
}

/// Returns a flag for each seat tied for the most total vegetables when E135
/// is in play. The total includes supply, farm fields, and card fields once.
fn e135_most_vegetable_winners<'a>(
    players: impl ExactSizeIterator<Item = &'a Player> + Clone,
    definitions: &[CardDefinition],
) -> Vec<bool> {
    let seats = players.len();
    if !players.clone().any(|player| {
        player_holds_end_game_bonus(player, definitions, ScoreBonusRule::MostTotalVegetables)
    }) {
        return vec![false; seats];
    }

    let veg_counts: Vec<u32> = players
        .map(|player| player.total_crop(Crop::Vegetable))
        .collect();
    let Some(&max_vegetables) = veg_counts.iter().max() else {
        return vec![false; seats];
    };
    veg_counts
        .into_iter()
        .map(|count| count == max_vegetables)
        .collect()
}

/// Computes cross-player end-game bonuses for all players.
/// C135 compares every seat; E135 compares every seat and awards all tied
/// leaders, separating non-holder awards into the general `card_bonus` category.
pub fn compute_cross_player_end_game_bonuses(
    inputs: &[ScoringInput<'_>],
    definitions: &[CardDefinition],
) -> Vec<i32> {
    let players = inputs.iter().map(|input| input.player());
    let mut bonuses = vec![0; players.len()];

    // C135 村長 (Constable): if any player has the card in play, every
    // player with no negative scoring component receives 3 bonus points.
    if players.clone().any(|player| {
        player_holds_end_game_bonus(player, definitions, ScoreBonusRule::NoNegativePoints)
    }) {
        for (bonus, &input) in bonuses.iter_mut().zip(inputs) {
            if player_has_no_negative_points(definitions, input) {
                *bonus += 3;
            }
        }
    }

    // D157: +3 VP if the player is the sole owner of 5 family members.
    let mut five = players.clone().enumerate().filter(|(_, p)| p.family == 5);
    if let Some((i, owner)) = five.next() {
        if five.next().is_none()
            && player_holds_end_game_bonus(owner, definitions, ScoreBonusRule::SoleFivePeople)
        {
            bonuses[i] += 3;
        }
    }

    // Every tied global leader earns E135's 3 points, including non-holders.
    let e135_winners = e135_most_vegetable_winners(players.clone(), definitions);
    for (i, is_winner) in e135_winners.into_iter().enumerate() {
        if is_winner {
            bonuses[i] += 3;
        }
    }

    // E154 辺境伯 (Margrave): while the holder lives in a stone house, +1 VP
    // per player (any seat) living in a wood or clay house. The holder lives
    // in stone, so it never counts itself.
    let wood_or_clay_houses = players
        .clone()
        .filter(|player| matches!(player.house, House::Wood | House::Clay))
        .count() as i32;
    for (i, player) in players.clone().enumerate() {
        if player.house == House::Stone
            && player_holds_end_game_bonus(
                player,
                definitions,
                ScoreBonusRule::StoneHouseWoodClayOpponents,
            )
        {
            bonuses[i] += wood_or_clay_houses;
        }
    }

    // D154 煙突掃除人 (Chimney Sweep): +1 VP per other player living in a Stone house.
    let player_houses: Vec<crate::construction_cost_pipeline::HouseMaterial> = players
        .clone()
        .map(|p| match p.house {
            House::Wood => crate::construction_cost_pipeline::HouseMaterial::Wood,
            House::Clay => crate::construction_cost_pipeline::HouseMaterial::Clay,
            House::Stone => crate::construction_cost_pipeline::HouseMaterial::Stone,
        })
        .collect();
    for (i, p) in players.enumerate() {
        if p.played_cards.iter().any(|id| id == "D154") {
            let extra =
                crate::construction_cost_pipeline::score_d154_other_stone_houses(i, &player_houses);
            bonuses[i] += extra as i32;
        }
    }

    bonuses
}

/// Returns E135's 3-point awards to tied global vegetable leaders who do not
/// hold the card. These awards are folded into `card_bonus`, while awards to a
/// card holder remain in `cross_player_card_bonus` for score breakdown stability.
pub(crate) fn compute_e135_non_holder_end_game_bonuses(
    players: &[Player],
    definitions: &[CardDefinition],
) -> Vec<i32> {
    let e135_winners = e135_most_vegetable_winners(players.iter(), definitions);
    players
        .iter()
        .zip(e135_winners)
        .map(|(player, is_winner)| {
            if is_winner
                && !player_holds_end_game_bonus(
                    player,
                    definitions,
                    ScoreBonusRule::MostTotalVegetables,
                )
            {
                3
            } else {
                0
            }
        })
        .collect()
}

/// C136 牧場長 metric: highest livestock capacity of any ONE of the player's
/// fenced pastures (stables multiply the 2 animals per cell, plus any capacity
/// bonus). A player without a pasture has capacity 0, and a table without any
/// fenced pasture has no "pasture of highest capacity", so nobody scores.
/// The capacity of ONE pasture is compared, never the sum over pastures.
fn best_single_pasture_capacity(player: &Player) -> u32 {
    player
        .pastures
        .iter()
        .map(|pasture| player.pasture_capacity(pasture))
        .max()
        .unwrap_or(0)
}
