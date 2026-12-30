//! D146 荷物運搬人 (Porter) 検証 — 正規配達・通常対局の自動効果経路。
//!
//! 印刷ルール: 累積スペースから同種の建築資材 (wood/clay/reed/stone のみ。
//! 食料・作物・家畜は対象外) を4個以上取るたび、その同種の建築資材1と食料1を
//! 追加で得る (強制, frequency=every_use)。取得前の実累積 (snapshot=before_event)
//! を評価し、他カードの追加資材や別種合計を加算しない。
//!
//! これらのテストはエンジンの本番 after-worker ディスパッチ
//! (`dispatch_after_worker_with_previous` — エンジンの
//! `apply_post_work_card_effects` が `Game::apply` から実際に呼ぶ本番関数) を
//! 駆動し、取取得前スナップショット (previous_accumulations) を直接差し込む。
//! これはテスト専用フックではなく、通常対局の正準経路と同一のコードである。
//!
//! 旧 needs_resolution (V01 after_take_from_accumulation / V03
//! accumulation_per_good_threshold / V03 same_good_as_taken) は、現 main では
//! `CardEffect::AfterWorkerAccumulationCountGain` + `matcher=BuildingMaterials`
//! + `AccumulationCountMode::AtLeast` + `bonus_same_good` により実装済み
//! (`src/cards/band_d.rs` の `D146` 定義、`src/card_events/worker.rs` の
//! `handle_after_worker_accumulation_count_gain` / `accumulation_pre_count`)。

use agricola_re_ai::card_events::dispatch_after_worker_with_previous;
use agricola_re_ai::cards::{
    verified_band_a_cards, verified_band_b_cards, verified_band_c_cards, verified_band_d_cards,
    verified_band_e_cards, CardSet, CardState,
};
use agricola_re_ai::model::{Player, Space};
use std::collections::{BTreeMap, BTreeSet};

fn batch_set() -> CardSet {
    let mut definitions = verified_band_a_cards();
    definitions.extend(verified_band_b_cards());
    definitions.extend(verified_band_c_cards());
    definitions.extend(verified_band_d_cards());
    definitions.extend(verified_band_e_cards());
    CardSet { definitions }
}

/// 正規 after-worker ディスパッチを `actor` が `space` を使用した形で駆動し、
/// 取取得前の建築資材スナップショット `pre_goods` を差し込む。全席を返すので
/// 所有者限定 (owner-only) の挙動も検証できる。
fn run(
    actor: usize,
    space: Space,
    ordinal: u8,
    pre_goods: &[(Space, u32)],
    played_by_seat: &[Vec<&str>],
) -> Vec<Player> {
    let set = batch_set();
    let mut players: Vec<Player> = (0..played_by_seat.len())
        .map(|i| Player::new(i, 0))
        .collect();
    for (player, cards) in players.iter_mut().zip(played_by_seat.iter()) {
        player.played_cards = cards.iter().map(|s| (*s).to_owned()).collect();
    }
    let mut cards = CardState::default();
    let mut market: Vec<agricola_re_ai::model::Improvement> = Vec::new();
    let mut well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
    let used: BTreeSet<Space> = BTreeSet::new();
    let mut accumulations: BTreeMap<Space, u32> = BTreeMap::new();
    let animal_accumulations: BTreeMap<Space, u32> = BTreeMap::new();
    let mut budget: u32 = 64;
    let mut uses: BTreeMap<String, u32> = BTreeMap::new();
    let mut uses_game: BTreeMap<String, u32> = BTreeMap::new();
    let limits: BTreeMap<String, u32> = BTreeMap::new();
    let mut pending = None;
    let mut well_schedule: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
    let pre_goods: BTreeMap<Space, u32> = pre_goods.iter().copied().collect();
    let pre_animals: BTreeMap<Space, u32> = BTreeMap::new();
    dispatch_after_worker_with_previous(
        &set,
        actor,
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
        &mut animal_accumulations,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        false,
        &mut well_schedule,
        None,
        Some(&pre_goods),
        Some(&pre_animals),
        ordinal,
        Vec::new(),
    )
    .expect("after-worker dispatch must succeed");
    assert!(pending.is_none(), "no pending decision expected for D146");
    players
}

#[test]
fn d146_take_four_building_resource_grants_one_and_food() {
    // 陽性: 建築資材累積スペースが取得前4以上なら、同種+1 と食料+1。
    let p = run(0, Space::Forest, 1, &[(Space::Forest, 4)], &[vec!["D146"]]);
    assert_eq!(
        (p[0].supply.wood, p[0].supply.food),
        (1, 1),
        "4 wood -> +1 wood +1 food"
    );

    let p = run(0, Space::ClayPit, 1, &[(Space::ClayPit, 4)], &[vec!["D146"]]);
    assert_eq!(
        (p[0].supply.clay, p[0].supply.food),
        (1, 1),
        "4 clay -> +1 clay +1 food"
    );

    let p = run(0, Space::ReedBank, 1, &[(Space::ReedBank, 4)], &[vec!["D146"]]);
    assert_eq!(
        (p[0].supply.reed, p[0].supply.food),
        (1, 1),
        "4 reed -> +1 reed +1 food"
    );

    let p = run(
        0,
        Space::WesternQuarry,
        1,
        &[(Space::WesternQuarry, 4)],
        &[vec!["D146"]],
    );
    assert_eq!(
        (p[0].supply.stone, p[0].supply.food),
        (1, 1),
        "4 stone -> +1 stone +1 food"
    );
}

#[test]
fn d146_take_three_building_resource_grants_nothing() {
    // 陰性: 閾値は厳密に4。3では発火しない。
    let p = run(0, Space::Forest, 1, &[(Space::Forest, 3)], &[vec!["D146"]]);
    assert_eq!(
        (p[0].supply.wood, p[0].supply.food),
        (0, 0),
        "3 wood -> nothing"
    );

    let p = run(0, Space::ClayPit, 1, &[(Space::ClayPit, 3)], &[vec!["D146"]]);
    assert_eq!(
        (p[0].supply.clay, p[0].supply.food),
        (0, 0),
        "3 clay -> nothing"
    );
}

#[test]
fn d146_food_accumulation_does_not_trigger() {
    // 陰性: 食料は建築資材ではない。Fishing / TravelingPlayers で4食料を取っても不発。
    let p = run(0, Space::Fishing, 1, &[(Space::Fishing, 4)], &[vec!["D146"]]);
    assert_eq!(
        (
            p[0].supply.wood,
            p[0].supply.clay,
            p[0].supply.reed,
            p[0].supply.stone,
            p[0].supply.food
        ),
        (0, 0, 0, 0, 0),
        "4 food -> no bonus (food is not a building material)"
    );

    let p = run(
        0,
        Space::TravelingPlayers,
        1,
        &[(Space::TravelingPlayers, 4)],
        &[vec!["D146"]],
    );
    assert_eq!(p[0].supply.food, 0, "4 food from traveling players -> no bonus");
}

#[test]
fn d146_only_owner_of_taken_space_gains() {
    // 陽性 (所有者): seat0 が D146 を保持し Forest 4 を取る -> 得る。
    let p = run(0, Space::Forest, 1, &[(Space::Forest, 4)], &[vec!["D146"]]);
    assert_eq!(
        (p[0].supply.wood, p[0].supply.food),
        (1, 1),
        "owner who takes gains"
    );

    // 陰性 (他席): seat0 が取るが D146 を持たず、seat1 が D146 を持つが取らない。
    // どちらも得ない (after-worker は配置した席のカードだけ解決)。
    let p = run(0, Space::Forest, 1, &[(Space::Forest, 4)], &[vec![], vec!["D146"]]);
    assert_eq!(p[0].supply.wood, 0, "non-owner actor gains no wood");
    assert_eq!(p[0].supply.food, 0, "non-owner actor gains no food");
    assert_eq!(
        p[1].supply.wood, 0,
        "D146 owner who did not take gains no wood"
    );
    assert_eq!(
        p[1].supply.food, 0,
        "D146 owner who did not take gains no food"
    );
}

#[test]
fn d146_measures_space_pretake_not_owner_supply() {
    // D146 は「累積スペースの取得前在庫」で判定し、所有者の手持ちストックは見ない。
    // スペースが3なら、別カードで手持ちを4にしても発火しない (3 -> 4 にならない)。
    let p = run(0, Space::Forest, 1, &[(Space::Forest, 3)], &[vec!["D146"]]);
    assert_eq!(p[0].supply.wood, 0, "space had 3 wood -> no bonus");
    assert_eq!(p[0].supply.food, 0, "space had 3 wood -> no food");

    // 閾値は厳密に4。4なら発火。
    let p = run(0, Space::Forest, 1, &[(Space::Forest, 4)], &[vec!["D146"]]);
    assert_eq!(
        (p[0].supply.wood, p[0].supply.food),
        (1, 1),
        "space had 4 wood -> bonus"
    );
}
