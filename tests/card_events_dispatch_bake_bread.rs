//! card_events ディスパッチャ基盤の直接テスト (t_84db9868)。
//!
//! 基盤カードが名指しする `dispatch_before_bake_bread` / `dispatch_after_bake_bread` が
//! 実カード (D066 / C061) の効果を発火することを、エンジン経由ではなくディスパッチャを
//! 直接呼び出して示す。発火後の解消と資源移動は tests/bakery_linked_cards.rs が
//! エンジン経路で既に担保しているため、ここでは「dispatch_* を呼ぶとカード効果が
//! pending として立ち上がる / 条件不成立では立ち上がらない」を直接ピン留めする。

use agricola_re_ai::card_events::{dispatch_after_bake_bread, dispatch_before_bake_bread};
use agricola_re_ai::cards::{
    verified_band_a_cards, verified_band_b_cards, verified_band_c_cards, verified_band_d_cards,
    verified_band_e_cards, CardSet, CardState,
};
use agricola_re_ai::model::{Good, Improvement, Player, Space};
use agricola_re_ai::pending::{PendingDecision, PendingKind, Transition};
use std::collections::{BTreeMap, BTreeSet};

fn batch_set() -> CardSet {
    let mut definitions = verified_band_a_cards();
    definitions.extend(verified_band_b_cards());
    definitions.extend(verified_band_c_cards());
    definitions.extend(verified_band_d_cards());
    definitions.extend(verified_band_e_cards());
    CardSet { definitions }
}

/// dispatch_* 呼び出しに必要な最小限の状態一式。
struct Rig {
    players: Vec<Player>,
    cards: CardState,
    market: Vec<Improvement>,
    well: BTreeMap<u8, Vec<usize>>,
    used: BTreeSet<Space>,
    occupants: BTreeMap<Space, Vec<usize>>,
    budget: u32,
    uses: BTreeMap<String, u32>,
    limits: BTreeMap<String, u32>,
    pending: Option<PendingDecision>,
}

impl Rig {
    fn new(played: &[&str], supply: &[(Good, u32)]) -> Self {
        let mut player = Player::new(0, 0);
        player.played_cards = played.iter().map(|s| (*s).to_owned()).collect();
        for (good, amount) in supply {
            player.supply.set(*good, *amount);
        }
        Self {
            players: vec![player],
            cards: CardState::default(),
            market: Vec::new(),
            well: BTreeMap::new(),
            used: BTreeSet::new(),
            occupants: BTreeMap::new(),
            budget: 64,
            uses: BTreeMap::new(),
            limits: BTreeMap::new(),
            pending: None,
        }
    }

    fn dispatch_before(&mut self) -> Transition {
        dispatch_before_bake_bread(
            &batch_set(),
            0,
            &mut self.cards,
            &mut self.players,
            &mut self.market,
            &mut self.well,
            4,
            &self.used,
            &self.occupants,
            &mut self.budget,
            &mut self.uses,
            &self.limits,
            &mut self.pending,
            false,
        )
        .expect("before-bake dispatch must succeed")
    }

    fn dispatch_after(&mut self) -> Transition {
        dispatch_after_bake_bread(
            &batch_set(),
            0,
            &mut self.cards,
            &mut self.players,
            &mut self.market,
            &mut self.well,
            4,
            &self.used,
            &mut self.budget,
            &mut self.uses,
            &self.limits,
            &mut self.pending,
            false,
        )
        .expect("after-bake dispatch must succeed")
    }
}

#[test]
fn dispatch_after_bake_bread_fires_c061_optional_exchange() {
    // C061 ビールジョッキ: 焼き後に残り穀物1を食料2+ボーナス点1に交換できる。
    let mut rig = Rig::new(&["C061"], &[(Good::Grain, 1)]);
    let transition = rig.dispatch_after();
    assert!(
        matches!(transition, Transition::Paused(_)),
        "an affordable after-bake exchange must pause for a decision"
    );
    let pending = rig.pending.as_ref().expect("a decision must be pending");
    match &pending.kind {
        PendingKind::AfterBakeBreadOptionalExchange {
            source_card,
            give,
            give_amount,
            receive,
            receive_amount,
            bonus_points,
        } => {
            assert_eq!(source_card, "C061");
            assert_eq!((*give, *give_amount), (Good::Grain, 1));
            assert_eq!((*receive, *receive_amount), (Good::Food, 2));
            assert_eq!(*bonus_points, 1);
        }
        other => panic!("unexpected pending kind: {other:?}"),
    }
}

#[test]
fn dispatch_after_bake_bread_without_grain_offers_no_choice() {
    // 交換コストを払えない場合、pending は立たず Completed で返る。
    let mut rig = Rig::new(&["C061"], &[]);
    let transition = rig.dispatch_after();
    assert_eq!(transition, Transition::Completed);
    assert!(rig.pending.is_none());
}

#[test]
fn dispatch_after_bake_bread_ignores_cards_without_after_bake_effect() {
    // C048 農園 (AfterWorkerSpaceBakeBread 系) は AfterBakeBread サイトでは発火しない。
    let mut rig = Rig::new(&["C048"], &[(Good::Grain, 5)]);
    let transition = rig.dispatch_after();
    assert_eq!(transition, Transition::Completed);
    assert!(rig.pending.is_none());
}

#[test]
fn dispatch_before_bake_bread_fires_d066_optional_exchange() {
    // D066 陶磁器: 焼きの直前に粘土1を穀物1に交換できる。
    let mut rig = Rig::new(&["D066"], &[(Good::Clay, 1)]);
    let transition = rig.dispatch_before();
    assert!(matches!(transition, Transition::Paused(_)));
    let pending = rig.pending.as_ref().expect("a decision must be pending");
    match &pending.kind {
        PendingKind::BeforeBakeBreadOptionalExchange {
            source_card,
            give,
            give_amount,
            receive,
            receive_amount,
            ..
        } => {
            assert_eq!(source_card, "D066");
            assert_eq!((*give, *give_amount), (Good::Clay, 1));
            assert_eq!((*receive, *receive_amount), (Good::Grain, 1));
        }
        other => panic!("unexpected pending kind: {other:?}"),
    }
}

#[test]
fn dispatch_before_bake_bread_without_clay_offers_no_choice() {
    let mut rig = Rig::new(&["D066"], &[]);
    let transition = rig.dispatch_before();
    assert_eq!(transition, Transition::Completed);
    assert!(rig.pending.is_none());
}
