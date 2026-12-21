//! End-of-game bonus scoring and cross-player comparative bonus calculation.
//! Split from `src/cards/mod.rs` (Issue #2113) with no behavior changes.

use super::*;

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
                    let majors = player.improvements.len() as u32;
                    let minors = player
                        .played_cards
                        .iter()
                        .filter(|id| {
                            definition(id).is_some_and(|d| d.kind == CardKind::MinorImprovement)
                        })
                        .count() as u32;
                    let occs = player
                        .played_cards
                        .iter()
                        .filter(|id| definition(id).is_some_and(|d| d.kind == CardKind::Occupation))
                        .count() as u32;
                    bonus = bonus.saturating_add(majors.min(minors).min(occs));
                }
            }
        }
    }
    bonus
}

/// Calculated at read time from public played cards; it is never added to the
/// immutable printed-points counter and therefore cannot be counted twice.
pub fn end_game_bonus(set: &CardSet, player: &Player) -> i32 {
    end_game_bonus_for_definitions(&set.definitions, player)
}

/// Points carried by an all-player end-game rule (used by the effect
/// resource-amount sanity check).
pub(super) fn all_player_end_game_bonus_points(rule: AllPlayerScoreBonusRule) -> i32 {
    match rule {
        AllPlayerScoreBonusRule::MostPastures(points) => points,
        AllPlayerScoreBonusRule::MostFieldVegetables(points) => points,
        AllPlayerScoreBonusRule::MostFencedStables(points) => points,
        // A136 監督官: the highest reached tier (1/2/3+ of each building
        // resource -> 1/3/5 points) bounds the effect sanity check.
        AllPlayerScoreBonusRule::AllBuildingResourcesThresholds => 5,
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
                    AllPlayerScoreBonusRule::AllBuildingResourcesThresholds => players
                        .iter()
                        .map(|p| {
                            // A136 監督官: each player with at least 1/2/3 of
                            // EVERY building resource (wood, clay, reed,
                            // stone) gets 1/3/5 bonus points. Only the highest
                            // reached tier scores (not cumulative); a missing
                            // building resource scores nothing.
                            let min_building = [Good::Wood, Good::Clay, Good::Reed, Good::Stone]
                                .iter()
                                .map(|&good| p.supply.get(good))
                                .min()
                                .unwrap_or(0);
                            match min_building {
                                0 => 0,
                                1 => 1,
                                2 => 3,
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
pub fn end_game_bonus_for_definitions(definitions: &[CardDefinition], player: &Player) -> i32 {
    let definition = |id: &String| definitions.iter().find(|card| &card.id == id);
    let base: i32 = player
        .played_cards
        .iter()
        .filter_map(definition)
        .flat_map(|card| card.effects.iter())
        .map(|effect| match effect {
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
                    player.improvements.len().min(unused_scoring_spaces(player)) as i32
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
                ScoreBonusRule::MinusPerHandCard => -(player.hand_size as i32),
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
                    // C059: the 5th and 6th vegetable in supply each score 1 point.
                    player.supply.vegetable.saturating_sub(4).min(2) as i32
                }
                // Only standings have all seats available; do not also score locally.
                ScoreBonusRule::MostTotalVegetables | ScoreBonusRule::SoleFivePeople => 0,
                ScoreBonusRule::NoNegativePoints => {
                    // C135 村長: at end-game scoring, 3 bonus points to all players
                    // who have never had negative points. This is computed
                    // cross-player when all player states are available.
                    // Currently 0 as this hand-less function only accesses
                    // the owner's state; cross-player scoring is pending.
                    0
                }
                ScoreBonusRule::HighestAnimalCapacity => {
                    // C136 牧場長 (Ranch Provost): the printed rule compares the
                    // whole player table ("the player with the most capacity in one
                    // fenced pasture"), so a single-farm projection cannot decide it
                    // and returns 0. The all-player maximum is compared by
                    // `highest_capacity_cross_player_bonuses` and wired into
                    // `score::standings_with_cards`.
                    0
                }
                ScoreBonusRule::CattlePerTwo => (player.animal_count(Animal::Cattle) / 2) as i32,
                ScoreBonusRule::SheepPerThree => (player.animal_count(Animal::Sheep) / 3) as i32,
                ScoreBonusRule::WoodStoneSupplyPenalty => {
                    // E124: -1 per wood and per stone still in supply at
                    // scoring. Reed, clay, food, grain and vegetables are
                    // never penalized. Saturate the resource sum and the
                    // conversion so malformed/extreme state cannot overflow
                    // the signed score representation.
                    let goods = player.supply.wood.saturating_add(player.supply.stone);
                    -i32::try_from(goods).unwrap_or(i32::MAX)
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
                        .saturating_mul(player.hand_size as usize);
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
                ScoreBonusRule::GoodsPairsToPoints {
                    good_a,
                    good_b,
                    points_per_pair,
                    max_pairs,
                } => {
                    // E132: each (good_a, good_b) pair scores points_per_pair,
                    // capped at max_pairs. A resource counts in at most one pair
                    // (min), so there is no double use.
                    let a = player.supply.get(*good_a);
                    let b = player.supply.get(*good_b);
                    let pairs = a.min(b).min(*max_pairs);
                    (pairs as i32) * *points_per_pair
                }
            },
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
fn player_has_no_negative_points(definitions: &[CardDefinition], player: &Player) -> bool {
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
            ) && player.hand_size > 0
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
fn e135_most_vegetable_winners(players: &[Player], definitions: &[CardDefinition]) -> Vec<bool> {
    if !players.iter().any(|player| {
        player_holds_end_game_bonus(player, definitions, ScoreBonusRule::MostTotalVegetables)
    }) {
        return vec![false; players.len()];
    }

    let veg_counts: Vec<u32> = players
        .iter()
        .map(|player| player.total_crop(Crop::Vegetable))
        .collect();
    let Some(&max_vegetables) = veg_counts.iter().max() else {
        return vec![false; players.len()];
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
    players: &[Player],
    definitions: &[CardDefinition],
) -> Vec<i32> {
    let mut bonuses = vec![0; players.len()];

    // C135 村長 (Constable): if any player has the card in play, every
    // player with no negative scoring component receives 3 bonus points.
    if players.iter().any(|player| {
        player_holds_end_game_bonus(player, definitions, ScoreBonusRule::NoNegativePoints)
    }) {
        for (bonus, player) in bonuses.iter_mut().zip(players) {
            if player_has_no_negative_points(definitions, player) {
                *bonus += 3;
            }
        }
    }

    // D157: +3 VP if the player is the sole owner of 5 family members.
    let mut five = players.iter().enumerate().filter(|(_, p)| p.family == 5);
    if let Some((i, owner)) = five.next() {
        if five.next().is_none()
            && player_holds_end_game_bonus(owner, definitions, ScoreBonusRule::SoleFivePeople)
        {
            bonuses[i] += 3;
        }
    }

    // Every tied global leader earns E135's 3 points, including non-holders.
    let e135_winners = e135_most_vegetable_winners(players, definitions);
    for (i, is_winner) in e135_winners.into_iter().enumerate() {
        if is_winner {
            bonuses[i] += 3;
        }
    }

    // D154 煙突掃除人 (Chimney Sweep): +1 VP per other player living in a Stone house.
    let player_houses: Vec<crate::construction_cost_pipeline::HouseMaterial> = players
        .iter()
        .map(|p| match p.house {
            House::Wood => crate::construction_cost_pipeline::HouseMaterial::Wood,
            House::Clay => crate::construction_cost_pipeline::HouseMaterial::Clay,
            House::Stone => crate::construction_cost_pipeline::HouseMaterial::Stone,
        })
        .collect();
    for (i, p) in players.iter().enumerate() {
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
    let e135_winners = e135_most_vegetable_winners(players, definitions);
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

/// Highest livestock capacity of any ONE of the player's fenced pastures
/// (stables multiply the 2 animals per cell, plus any capacity bonus). A player
/// without a pasture has capacity 0 and therefore cannot be "the player with
/// the most capacity in one fenced pasture".
fn best_single_pasture_capacity(player: &Player) -> u32 {
    player
        .pastures
        .iter()
        .map(|pasture| player.pasture_capacity(pasture))
        .max()
        .unwrap_or(0)
}

/// C136 牧場長 (Ranch Provost): the end-game bonus that compares every player's
/// best single-pasture livestock capacity and awards 3 points to each card
/// holder tied for the maximum. The result is aligned with `players`; the
/// per-player entry point (`end_game_bonus_for_definitions`) returns 0 for the
/// rule because it sees one farm at a time.
///
/// Model notes: only players who actually hold the card can score, and the
/// maximum is taken over the whole table (not only over the holders), matching
/// the printed "the player with the most capacity in one fenced pasture".
pub fn highest_capacity_cross_player_bonuses(
    definitions: &[CardDefinition],
    players: &[Player],
) -> Vec<i32> {
    let definition = |id: &String| definitions.iter().find(|card| &card.id == id);
    let holds_c136 = |player: &Player| {
        player
            .played_cards
            .iter()
            .filter_map(definition)
            .flat_map(|card| card.effects.iter())
            .any(|effect| {
                matches!(
                    effect,
                    CardEffect::EndGameBonus {
                        rule: ScoreBonusRule::HighestAnimalCapacity
                    }
                )
            })
    };
    let capacities: Vec<u32> = players.iter().map(best_single_pasture_capacity).collect();
    let best = capacities.iter().copied().max().unwrap_or(0);
    if best == 0 {
        // Nobody owns a pasture, so nobody is "the player with the most
        // capacity in one fenced pasture".
        return vec![0; players.len()];
    }
    players
        .iter()
        .zip(&capacities)
        .map(|(player, capacity)| {
            let is_tied_for_best = *capacity == best && holds_c136(player);
            if is_tied_for_best {
                3
            } else {
                0
            }
        })
        .collect()
}
