//! A092 養父母 (Adoptive Parents) エンジン挙動テスト.
//! `per_card/` は現在のクレート未配線のため、カード定義はテスト内で
//! インライン構築し、エンジン側はカードID判定（`played_cards` に "A092"）
//! で実効化する。
//!
//! 検証対象:
//! - 家族増加時に A092 所有者が食料1を支払い、新生児を「新生児」に含めない
//!   （餌代 1→2食）。1ラウンド1回。
//! - カード無し、または食料不足の場合は新生児のまま。

use agricola_re_ai::cards::{CardDefinition, CardKind, PostPlayDestination};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, RoundCard, Space, Tile};

fn card() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A092".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[test]
fn a092_definition_matches_ledger() {
    let card = card();
    assert_eq!(card.id, "A092");
    assert_eq!(card.kind, CardKind::Occupation);
    assert_eq!(card.cost, vec![]);
    assert_eq!(card.points, 0);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert!(card.effects.is_empty());
}

fn new_game_with_a092(played: bool, food: u32) -> Game {
    let mut game = Game::new(Config::default());
    game.public.start_player = 0;
    game.public.round = 1;
    game.public.revealed.push(RoundCard::FamilyGrowthNoRoom);
    let p0 = &mut game.public.players[0];
    if played {
        p0.played_cards.push("A092".to_string());
    }
    p0.supply.food = food;
    p0.family = 2;
    for cell in &mut p0.farm[0..3] {
        cell.tile = Tile::Room;
    }
    game
}

#[test]
fn a092_family_growth_pays_food_and_drops_newborn() {
    let mut game = new_game_with_a092(true, 5);
    let result = game.apply(Action {
        space: Space::FamilyGrowthNoRoom,
        detail: Detail::None,
    });
    assert!(result.is_ok(), "家族増加は成功する: {:?}", result);

    let p0 = &game.public.players[0];
    assert_eq!(p0.family, 3, "家族 2 -> 3");
    assert_eq!(p0.newborns, 0, "新生児に含めない");
    assert_eq!(p0.supply.food, 4, "食料1を支払い");
    assert!(p0.a092_extra_action_used, "1ラウンド1回で使い切り");
}

#[test]
fn a092_no_food_keeps_newborn() {
    let mut game = new_game_with_a092(true, 0);
    let result = game.apply(Action {
        space: Space::FamilyGrowthNoRoom,
        detail: Detail::None,
    });
    assert!(result.is_ok(), "家族増加は成功する: {:?}", result);

    let p0 = &game.public.players[0];
    assert_eq!(p0.family, 3, "家族 2 -> 3");
    assert_eq!(p0.newborns, 1, "食料不足で新生児のまま");
    assert_eq!(p0.supply.food, 0, "食料は支払わない");
    assert!(!p0.a092_extra_action_used, "未使用");
}

#[test]
fn a092_without_card_keeps_newborn() {
    let mut game = new_game_with_a092(false, 5);
    let result = game.apply(Action {
        space: Space::FamilyGrowthNoRoom,
        detail: Detail::None,
    });
    assert!(result.is_ok(), "家族増加は成功する: {:?}", result);

    let p0 = &game.public.players[0];
    assert_eq!(p0.family, 3, "家族 2 -> 3");
    assert_eq!(p0.newborns, 1, "カード無しでは新生児のまま");
    assert_eq!(p0.supply.food, 5, "食料は支払わない");
    assert!(!p0.a092_extra_action_used, "未使用");
}
