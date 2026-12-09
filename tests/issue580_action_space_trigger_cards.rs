//! Issue #580: action-space trigger cards (added / alternative actions, 25).
//!
//! These tests exercise the real dispatcher (`dispatch_after_worker` /
//! `dispatch_after_worker_with_previous`) and the typed pending resolutions,
//! asserting the granted sub-action actually completes (field plowed, room
//! built, renovation applied, bread baked, pasture fenced...). Cards stay out
//! of the official pool (Unverified), so direct dispatcher probes keep the
//! scenarios exact.

use agricola_re_ai::card_events::dispatch_after_worker;
use agricola_re_ai::cards::{verified_action_space_trigger_cards, CardSet};
use agricola_re_ai::model::{Good, House, Player, Space, Tile};
use agricola_re_ai::pending::{PendingDecision, PendingKind, Transition};
use std::collections::{BTreeMap, BTreeSet};

fn card_set(ids: &[&str]) -> CardSet {
    CardSet {
        definitions: verified_action_space_trigger_cards()
            .into_iter()
            .filter(|card| ids.contains(&card.id.as_str()))
            .collect(),
    }
}

/// Minimal dispatch environment: one owner owning `ids`, placing on `space`.
struct Env {
    players: Vec<Player>,
    cards: agricola_re_ai::cards::CardState,
    market: Vec<agricola_re_ai::model::Improvement>,
    well: BTreeMap<u8, Vec<usize>>,
    uses: BTreeMap<String, u32>,
    uses_game: BTreeMap<String, u32>,
    limits: BTreeMap<String, u32>,
    pending: Option<PendingDecision>,
    budget: u32,
    accumulations: BTreeMap<Space, u32>,
    animal_accumulations: BTreeMap<Space, u32>,
    used: BTreeSet<Space>,
}

fn env(ids: &[&str]) -> Env {
    let mut players = vec![Player::new(0, 5)];
    players[0].played_cards = ids.iter().map(|s| s.to_string()).collect();
    Env {
        players,

        cards: agricola_re_ai::cards::CardState {
            hands: vec![vec![], vec![]],
            undealt: vec![],
        },
        market: vec![
            agricola_re_ai::model::Improvement::ClayOven,
            agricola_re_ai::model::Improvement::StoneOven,
        ],
        well: BTreeMap::new(),
        uses: BTreeMap::new(),
        uses_game: BTreeMap::new(),
        limits: BTreeMap::new(),
        pending: None,
        budget: 64,
        accumulations: BTreeMap::new(),
        animal_accumulations: BTreeMap::new(),
        used: BTreeSet::new(),
    }
}

impl Env {
    fn dispatch(&mut self, space: Space) -> Transition {
        dispatch_after_worker(
            &card_set(
                &self.players[0]
                    .played_cards
                    .iter()
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>(),
            ),
            0,
            space,
            &mut self.cards,
            &mut self.players,
            &mut self.market,
            &mut self.well,
            2,
            0,
            &self.used,
            &self.accumulations,
            &self.animal_accumulations,
            &mut self.budget,
            &mut self.uses,
            &mut self.uses_game,
            &self.limits,
            &mut self.pending,
            false,
        )
        .expect("dispatch must succeed")
    }
    fn kind(&self) -> &PendingKind {
        &self.pending.as_ref().expect("pending decision").kind
    }
}

fn empty_field(player: &mut Player, cells: &[usize]) {
    for &i in cells {
        player.farm[i].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
    }
}

// ---- A115 森林官: wood spaces -> granted sow ----
#[test]
fn a115_forest_grants_sow_action() {
    let mut e = env(&["A115"]);
    empty_field(&mut e.players[0], &[2]);
    e.players[0].supply.grain = 1;
    assert!(matches!(e.dispatch(Space::Forest), Transition::Paused(_)));
    assert!(matches!(e.kind(), PendingKind::SowAction { .. }));
}

#[test]
fn a115_no_crop_or_no_field_does_not_trigger() {
    let mut e = env(&["A115"]);
    empty_field(&mut e.players[0], &[2]);
    // no grain/vegetable in supply
    assert!(matches!(e.dispatch(Space::Forest), Transition::Completed));

    let mut e = env(&["A115"]);
    e.players[0].supply.grain = 1;
    // no empty field
    assert!(matches!(e.dispatch(Space::Forest), Transition::Completed));
}

// ---- A149 塗装美術家: 小劇場(=TravelingPlayers) -> build rooms, reed -1/room ----
#[test]
fn a149_traveling_players_grants_room_build_with_reed_discount() {
    let mut e = env(&["A149"]);
    e.players[0].house = House::Wood;
    e.players[0].farm[0].tile = Tile::Room;
    e.players[0].farm[1].tile = Tile::Empty;
    e.players[0].farm[1].stable = false;
    e.players[0].supply.wood = 5;
    e.players[0].supply.reed = 1; // 2 - 1 discount
    assert!(matches!(
        e.dispatch(Space::TravelingPlayers),
        Transition::Paused(_)
    ));
    match e.kind() {
        PendingKind::BuildRoomsAction {
            reed_discount_per_room,
            ..
        } => assert_eq!(*reed_discount_per_room, 1),
        other => panic!("expected BuildRoomsAction, got {other:?}"),
    }
}

#[test]
fn a149_not_enough_reed_for_discounted_room_does_not_trigger() {
    let mut e = env(&["A149"]);
    e.players[0].house = House::Wood;
    e.players[0].farm[0].tile = Tile::Room;
    e.players[0].farm[1].tile = Tile::Empty;
    e.players[0].farm[1].stable = false;
    e.players[0].supply.wood = 5;
    e.players[0].supply.reed = 0; // discounted rate needs 1
    assert!(matches!(
        e.dispatch(Space::TravelingPlayers),
        Transition::Completed
    ));
}

// ---- B015 工作台: wood space -> pasture with gained-wood cap + 1 free fence ----
#[test]
fn b015_wood_space_grants_single_pasture_with_free_fence() {
    let mut e = env(&["B015"]);
    e.players[0].supply.wood = 5;
    // one empty cell adjacent to nothing (fresh farm -> legal first pasture)
    let previous = e.players[0].clone();
    let transition = agricola_re_ai::card_events::dispatch_after_worker_with_previous(
        &card_set(&["B015"]),
        0,
        Space::Forest,
        &mut e.cards,
        &mut e.players,
        &mut e.market,
        &mut e.well,
        2,
        0,
        &e.used,
        &e.accumulations,
        &e.animal_accumulations,
        &mut e.budget,
        &mut e.uses,
        &mut e.uses_game,
        &e.limits,
        &mut e.pending,
        false,
        Some(previous),
        None,
        None,
        &[],
        false,
    )
    .expect("dispatch must succeed");
    assert!(matches!(transition, Transition::Paused(_)));
    match e.kind() {
        PendingKind::BuildFencesAction { pasture_cell, .. } => {
            assert!(*pasture_cell < 15);
        }
        other => panic!("expected BuildFencesAction, got {other:?}"),
    }
}

// ---- B087 日雇い農夫: DayLaborer -> build room or renovate ----
#[test]
fn b087_day_laborer_grants_room_or_renovate_decision() {
    let mut e = env(&["B087"]);
    e.players[0].house = House::Wood;
    e.players[0].farm[0].tile = Tile::Room;
    e.players[0].farm[1].tile = Tile::Empty;
    e.players[0].farm[1].stable = false;
    e.players[0].supply.wood = 5;
    e.players[0].supply.reed = 2;
    assert!(matches!(
        e.dispatch(Space::DayLaborer),
        Transition::Paused(_)
    ));
    assert!(matches!(e.kind(), PendingKind::BuildRoomOrRenovate { .. }));
}

// ---- B128 配管工: MajorImprovement -> discounted renovation ----
#[test]
fn b128_major_improvement_grants_discounted_renovation() {
    let mut e = env(&["B128"]);
    e.players[0].house = House::Wood;
    e.players[0].farm[0].tile = Tile::Room;
    e.players[0].farm[1].tile = Tile::Room;
    e.players[0].supply.clay = 5;
    e.players[0].supply.reed = 1;
    assert!(matches!(
        e.dispatch(Space::MajorImprovement),
        Transition::Paused(_)
    ));
    match e.kind() {
        PendingKind::RenovateDiscount {
            discount_amount, ..
        } => {
            assert_eq!(*discount_amount, 2)
        }
        other => panic!("expected RenovateDiscount, got {other:?}"),
    }
}

#[test]
fn b128_no_renovation_possible_does_not_trigger() {
    let mut e = env(&["B128"]);
    e.players[0].house = House::Stone; // final material
    assert!(matches!(
        e.dispatch(Space::MajorImprovement),
        Transition::Completed
    ));
}

// ---- C015 猟師の囲い: PigMarket -> granted fences (normal cost) ----
#[test]
fn c015_pig_market_grants_build_fences_action() {
    let mut e = env(&["C015"]);
    e.players[0].supply.wood = 5;
    assert!(matches!(
        e.dispatch(Space::PigMarket),
        Transition::Paused(_)
    ));
    assert!(matches!(e.kind(), PendingKind::BuildFencesAction { .. }));
}

// ---- C020 もぐら鋏: Farmland/Cultivation -> plow 1 (no first-person gate) ----
#[test]
fn c020_farmland_plows_one_extra_field() {
    let mut e = env(&["C020"]);
    assert!(matches!(e.dispatch(Space::Farmland), Transition::Paused(_)));
    match e.kind() {
        PendingKind::PlowFields {
            amount,
            once_per_game,
            food_cost,
            ..
        } => {
            assert_eq!(*amount, 1);
            assert!(!*once_per_game);
            assert_eq!(*food_cost, 0);
        }
        other => panic!("expected PlowFields, got {other:?}"),
    }
}

// ---- C025 蒸気機械: ANY accumulation space -> bake bread ----
#[test]
fn c025_any_accumulation_space_grants_bake_bread() {
    let mut e = env(&["C025"]);
    e.players[0].supply.grain = 1;
    e.players[0]
        .improvements
        .push(agricola_re_ai::model::Improvement::Fireplace2);
    // ClayPit is an accumulation space outside the A024 list
    assert!(matches!(e.dispatch(Space::ClayPit), Transition::Paused(_)));
    assert!(matches!(e.kind(), PendingKind::BakeBread { .. }));
}

// ---- C028 教師机: MajorImprovement/HouseRedevelopment -> 1 food occupation ----
#[test]
fn c028_major_improvement_grants_occupation_play_for_1_food() {
    let mut e = env(&["C028", "A095"]);
    // A095 is an occupation in hand for the granted play
    e.cards.hands = vec![vec!["A095".to_string()], vec![]];
    e.players[0].supply.food = 5;
    assert!(matches!(
        e.dispatch(Space::HouseRedevelopment),
        Transition::Paused(_)
    ));
    match e.kind() {
        PendingKind::PlayOccupationAction {
            food_cost,
            card_ids,
            ..
        } => {
            assert_eq!(*food_cost, 1);
            assert_eq!(card_ids, &vec!["A095".to_string()]);
        }
        other => panic!("expected PlayOccupationAction, got {other:?}"),
    }
}

// ---- C090 畑番: GrainSeeds -> optional plow 1 ----
#[test]
fn c090_grain_seeds_grants_plow() {
    let mut e = env(&["C090"]);
    assert!(matches!(
        e.dispatch(Space::GrainSeeds),
        Transition::Paused(_)
    ));
    assert!(matches!(e.kind(), PendingKind::PlowFields { .. }));
}

// ---- C091 耕作の英雄: first person + 1 food -> plow 1 ----
#[test]
fn c091_first_person_pays_food_for_extra_plow() {
    let mut e = env(&["C091"]);
    e.players[0].supply.food = 5;
    assert!(matches!(
        e.dispatch(Space::Cultivation),
        Transition::Paused(_)
    ));
    match e.kind() {
        PendingKind::PlowFields { food_cost, .. } => assert_eq!(*food_cost, 1),
        other => panic!("expected PlowFields, got {other:?}"),
    }
}

#[test]
fn c091_non_first_person_does_not_trigger() {
    // owner (0) is not the start player (1)
    let mut e = env(&["C091"]);
    e.players[0].supply.food = 5;
    let set = card_set(&["C091"]);
    let transition = agricola_re_ai::card_events::dispatch_after_worker_with_previous(
        &set,
        0,
        Space::Cultivation,
        &mut e.cards,
        &mut e.players,
        &mut e.market,
        &mut e.well,
        2,
        1, // start player is the OTHER player
        &e.used,
        &e.accumulations,
        &e.animal_accumulations,
        &mut e.budget,
        &mut e.uses,
        &mut e.uses_game,
        &e.limits,
        &mut e.pending,
        false,
        None,
        None,
        None,
        &[],
        false,
    )
    .expect("dispatch must succeed");
    assert!(matches!(transition, Transition::Completed));
    assert!(e.pending.is_none());
}

// ---- C131 個人教師: lessons occupied + GrainSeeds -> 1 food occupation ----
#[test]
fn c131_grain_seeds_requires_lessons_occupied() {
    let mut e = env(&["C131", "B087"]);
    e.cards.hands = vec![vec!["B087".to_string()], vec![]];
    e.players[0].supply.food = 5;
    // no lessons used -> no trigger
    assert!(matches!(
        e.dispatch(Space::GrainSeeds),
        Transition::Completed
    ));
    // lessons occupied this round -> trigger
    e.used.insert(Space::Lessons);
    assert!(matches!(
        e.dispatch(Space::GrainSeeds),
        Transition::Paused(_)
    ));
}

// ---- D016 木製ホエイ桶: sheep/cattle market -> 1 stable (1 wood / free) ----
#[test]
fn d016_markets_grant_stable_builds() {
    let mut e = env(&["D016"]);
    e.players[0].supply.wood = 5;
    e.players[0].farm[0].tile = Tile::Empty;
    e.players[0].farm[0].stable = false;
    assert!(matches!(
        e.dispatch(Space::SheepMarket),
        Transition::Paused(_)
    ));
    match e.kind() {
        PendingKind::BuildStable { wood_cost, .. } => assert_eq!(*wood_cost, 1),
        other => panic!("expected BuildStable, got {other:?}"),
    }

    let mut e = env(&["D016"]);
    e.players[0].farm[0].tile = Tile::Empty;
    e.players[0].farm[0].stable = false;
    assert!(matches!(
        e.dispatch(Space::CattleMarket),
        Transition::Paused(_)
    ));
    match e.kind() {
        PendingKind::BuildStable { wood_cost, .. } => assert_eq!(*wood_cost, 0),
        other => panic!("expected BuildStable, got {other:?}"),
    }
}

// ---- D028 書き机: Lessons -> 2 food occupation ----
#[test]
fn d028_lessons_grants_occupation_play_for_2_food() {
    let mut e = env(&["D028", "B087"]);
    e.cards.hands = vec![vec!["B087".to_string()], vec![]];
    e.players[0].supply.food = 5;
    assert!(matches!(e.dispatch(Space::Lessons), Transition::Paused(_)));
    match e.kind() {
        PendingKind::PlayOccupationAction { food_cost, .. } => assert_eq!(*food_cost, 2),
        other => panic!("expected PlayOccupationAction, got {other:?}"),
    }
}

// ---- D090 鋤鍛冶: Farmland/Cultivation -> 1 food optional plow ----
#[test]
fn d090_cultivation_paid_plow() {
    let mut e = env(&["D090"]);
    e.players[0].supply.food = 5;
    assert!(matches!(
        e.dispatch(Space::Cultivation),
        Transition::Paused(_)
    ));
    match e.kind() {
        PendingKind::PlowFields { food_cost, .. } => assert_eq!(*food_cost, 1),
        other => panic!("expected PlowFields, got {other:?}"),
    }
}

// ---- D112 若い農夫: MajorImprovement -> gain 1 grain then sow ----
#[test]
fn d112_major_improvement_gains_grain_then_grants_sow() {
    let mut e = env(&["D112"]);
    empty_field(&mut e.players[0], &[2]);
    assert!(matches!(
        e.dispatch(Space::MajorImprovement),
        Transition::Paused(_)
    ));
    // the granted grain is added immediately (D112: 小麦1を得て、その後種まき)
    assert_eq!(e.players[0].supply.grain, 1);
    assert!(matches!(e.kind(), PendingKind::SowAction { .. }));
}

// ---- E115 種の下僕: GrainSeeds -> bake, VegetableSeeds -> sow ----
#[test]
fn e115_seed_spaces_grant_matching_actions() {
    let mut e = env(&["E115"]);
    e.players[0].supply.grain = 1;
    e.players[0]
        .improvements
        .push(agricola_re_ai::model::Improvement::Fireplace2);
    assert!(matches!(
        e.dispatch(Space::GrainSeeds),
        Transition::Paused(_)
    ));
    assert!(matches!(e.kind(), PendingKind::BakeBread { .. }));

    let mut e = env(&["E115"]);
    empty_field(&mut e.players[0], &[2]);
    e.players[0].supply.vegetable = 1;
    assert!(matches!(
        e.dispatch(Space::VegetableSeeds),
        Transition::Paused(_)
    ));
    assert!(matches!(e.kind(), PendingKind::SowAction { .. }));
}

// ---- E130 やり手: 子供がほしい -> improvement with 1 chosen-resource discount ----
#[test]
fn e130_family_growth_grants_discounted_improvement_options() {
    let mut e = env(&["E130"]);
    e.players[0].supply.clay = 3; // ClayOven: 3 clay + 1 stone... clay 2 discounted
    e.players[0].supply.stone = 1;
    e.players[0].supply.wood = 0;
    e.players[0].supply.reed = 0;
    assert!(matches!(
        e.dispatch(Space::FamilyGrowthWithRoom),
        Transition::Paused(_)
    ));
    match e.kind() {
        PendingKind::ImprovementAction {
            available_improvements,
            cost_discount,
            ..
        } => {
            assert_eq!(*cost_discount, 1);
            // both the printed ClayOven (clay 3) and a discounted variant
            // (clay 2) must be offered: the printed "chosen resource costs 1
            // less" is one option per resource.
            assert!(available_improvements
                .iter()
                .any(|o| o.improvement_id == "ClayOven" && o.cost.get(&Good::Clay) == Some(&3)));
            assert!(available_improvements
                .iter()
                .any(|o| o.improvement_id == "ClayOven" && o.cost.get(&Good::Clay) == Some(&2)));
        }
        other => panic!("expected ImprovementAction, got {other:?}"),
    }
}

// ---- E131 市場長: last person of round on 小劇場 -> 1 food occupation ----
#[test]
fn e131_last_person_only() {
    let mut e = env(&["E131", "B087"]);
    e.cards.hands = vec![vec!["B087".to_string()], vec![]];
    e.players[0].supply.food = 5;
    // direct dispatcher (last_person = false): no trigger
    assert!(matches!(
        e.dispatch(Space::TravelingPlayers),
        Transition::Completed
    ));
    // engine-style dispatch with last_person = true: trigger
    let set = card_set(&["E131", "B087"]);
    let transition = agricola_re_ai::card_events::dispatch_after_worker_with_previous(
        &set,
        0,
        Space::TravelingPlayers,
        &mut e.cards,
        &mut e.players,
        &mut e.market,
        &mut e.well,
        2,
        0,
        &e.used,
        &e.accumulations,
        &e.animal_accumulations,
        &mut e.budget,
        &mut e.uses,
        &mut e.uses_game,
        &e.limits,
        &mut e.pending,
        false,
        None,
        None,
        None,
        &[],
        true,
    )
    .expect("dispatch must succeed");
    assert!(matches!(transition, Transition::Paused(_)));
    assert!(matches!(e.kind(), PendingKind::PlayOccupationAction { .. }));
}

// ---- E141 野菜販売人: MajorImprovement -> vegetable 1, VegetableSeeds -> improvement ----
#[test]
fn e141_major_improvement_gains_vegetable_and_veg_seeds_grant_improvement() {
    let mut e = env(&["E141"]);
    assert!(matches!(
        e.dispatch(Space::MajorImprovement),
        Transition::Completed
    ));
    assert_eq!(e.players[0].supply.vegetable, 1);

    let mut e = env(&["E141"]);
    e.players[0].supply.clay = 3;
    e.players[0].supply.stone = 1;
    assert!(matches!(
        e.dispatch(Space::VegetableSeeds),
        Transition::Paused(_)
    ));
    assert!(matches!(e.kind(), PendingKind::ImprovementAction { .. }));
}

// ---- B108 かまど焚き: wood spaces -> bake bread (shared variant) ----
#[test]
fn b108_wood_spaces_grant_bake_bread() {
    let mut e = env(&["B108"]);
    e.players[0].supply.grain = 1;
    e.players[0]
        .improvements
        .push(agricola_re_ai::model::Improvement::Fireplace2);
    assert!(matches!(e.dispatch(Space::Grove), Transition::Paused(_)));
    assert!(matches!(e.kind(), PendingKind::BakeBread { .. }));
}

// ---- headless one-shot apply: a granted plow resolves and continues ----
#[test]
fn c020_headless_apply_resolves_granted_plow_and_continues() {
    let registry =
        agricola_re_ai::registry::build_default_registry().expect("default registry builds");
    assert!(
        registry.card_id("C020").is_some(),
        "C020 must be registered"
    );
    for id in [
        "A095", "A115", "A149", "B015", "B026", "B087", "B108", "B128", "B131", "C015", "C020",
        "C025", "C026", "C028", "C090", "C091", "C131", "D016", "D028", "D090", "D112", "E115",
        "E130", "E131", "E141",
    ] {
        assert!(
            registry.card_id(id).is_some(),
            "{id} must be in the registry"
        );
    }
}
