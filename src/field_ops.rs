//! 畑上の作物スタック直接操作API（共通基盤）。
//!
//! A058 アスパラガスナイフ / A070 掘り取り機 / A071 掘り返しシャベル /
//! A072 石灰肥料 / C018 回転鋤 / C069 区画整理 / D070 わら肥料 のような
//! カードは、種まきアクションや収穫の畑フェイズの外で、畑に立っている
//! 作物スタックを直接動かす。本モジュールはそれらの操作の唯一の共有語彙
//! である（18枚の畑上農作物カード群の出し直し基盤、Kanban t_27ddfef5）。
//!
//! 契約（2016年改訂版 Lookout ルール）:
//! - 各関数は生の状態変更にすぎない。形状と前提の検証は行うが、カード
//!   トリガーは一切発火しない。種まき後のスキャン、収穫ディスパッチ、
//!   イベント予算、保留決定はどれも起動しない。カードのハンドラは
//!   `DispatchContext::player` に対して直接これらを呼ぶこと。
//! - [`crate::model::Tile::Field`] の `remaining` は畑に立っている品物の
//!   数（作物スタック）であり、スタックは常に1種類の作物だけを保持する。
//! - 捨てた品物は農場から消える。エンジンは共通ストックを追跡しないため、
//!   他の廃棄と同じく単に取り除かれる。
//! - 畑の石（[`crate::model::Cell::field_stones`]、C006 石取り作業）は独立
//!   のカウンタであり、本モジュールの操作は決して触れない。
//! - 収穫（畑フェイズの収量）とは別物である: 収穫はプレイヤーが共通ストック
//!   から品物を1つ得てスタックを1つ減らすが、[`take_crop`] はスタックの
//!   品物そのものをプレイヤーのストックへ移す。
use crate::engine::Result;
use crate::model::{Cell, Crop, Good, Player, Tile, FARM_CELLS};

/// The good a standing crop stack yields / holds.
pub fn good_of(crop: Crop) -> Good {
    if crop == Crop::Grain {
        Good::Grain
    } else {
        Good::Vegetable
    }
}

/// The crop stack standing on `cell`, as `(crop, count)`, or `None` when the
/// cell is out of range, is not a field, or the field is empty.
pub fn field_stack(player: &Player, cell: usize) -> Option<(Crop, u8)> {
    match player.farm.get(cell)?.tile {
        Tile::Field {
            crop: Some(crop),
            remaining,
        } if remaining > 0 => Some((crop, remaining)),
        _ => None,
    }
}

fn field_cell(player: &Player, cell: usize) -> Result<&Cell> {
    player
        .farm
        .get(cell)
        .filter(|c| matches!(c.tile, Tile::Field { .. }))
        .ok_or_else(|| "not a plowed field".into())
}

/// Take one good off a field's crop stack into the player's supply
/// (A058 アスパラガスナイフ / A070 掘り取り機 route). The stack good itself
/// moves: this is not a harvest yield (nothing is created from the common
/// stock). A field emptied this way becomes a plowed, unplanted field.
/// No card trigger fires.
pub fn take_crop(player: &mut Player, cell: usize) -> Result<Good> {
    let (crop, remaining) = field_stack(player, cell).ok_or("no crop standing on the field")?;
    let good = good_of(crop);
    let left = remaining - 1;
    player.farm[cell].tile = if left == 0 {
        Tile::Field {
            crop: None,
            remaining: 0,
        }
    } else {
        Tile::Field {
            crop: Some(crop),
            remaining: left,
        }
    };
    player.supply.gain(good, 1);
    Ok(good)
}

/// Move one crop from a field holding two or more goods to an empty
/// (plowed, unplanted) field (A071 掘り返しシャベル route). The moved crop
/// forms a stack of one on the target field. No card trigger fires.
pub fn move_crop(player: &mut Player, from: usize, to: usize) -> Result<Crop> {
    let (crop, remaining) = field_stack(player, from).ok_or("no crop standing on the field")?;
    if remaining < 2 {
        return Err("the source field holds fewer than two crops".into());
    }
    match field_cell(player, to)?.tile {
        Tile::Field {
            crop: None,
            remaining: 0,
        } => {}
        _ => return Err("the target field is not empty".into()),
    }
    let left = remaining - 1;
    player.farm[from].tile = if left == 0 {
        Tile::Field {
            crop: None,
            remaining: 0,
        }
    } else {
        Tile::Field {
            crop: Some(crop),
            remaining: left,
        }
    };
    player.farm[to].tile = Tile::Field {
        crop: Some(crop),
        remaining: 1,
    };
    Ok(crop)
}

/// Place one good on a field's crop stack (A072 石灰肥料 / D070 わら肥料
/// route). An empty field accepts any crop; a planted field accepts only its
/// standing kind. The placed good adds one harvest's worth to the stack —
/// this is NOT a sow action (the sow multipliers of 3 grain / 2 vegetables do
/// not apply) and no card trigger fires.
pub fn add_crop(player: &mut Player, cell: usize, crop: Crop) -> Result<()> {
    let standing = match field_cell(player, cell)?.tile {
        Tile::Field { crop: None, .. } => None,
        Tile::Field {
            crop: Some(standing),
            remaining,
        } => Some((standing, remaining)),
        _ => return Err("not a plowed field".into()),
    };
    player.farm[cell].tile = match standing {
        None => Tile::Field {
            crop: Some(crop),
            remaining: 1,
        },
        Some((standing, remaining)) => {
            if standing != crop {
                return Err("the field stack holds a different crop".into());
            }
            let next = remaining.checked_add(1).ok_or("crop stack overflow")?;
            Tile::Field {
                crop: Some(standing),
                remaining: next,
            }
        }
    };
    Ok(())
}

/// Remove `n` goods from a field's crop stack and discard them (B165 獲物
///調達人 route). All `n` must be present; discards leave the farm (the
/// engine does not track the common stock). Returns the number removed.
/// No card trigger fires.
pub fn discard_crops(player: &mut Player, cell: usize, n: u32) -> Result<u32> {
    if n == 0 {
        return Err("nothing to discard".into());
    }
    let (crop, remaining) = field_stack(player, cell).ok_or("no crop standing on the field")?;
    let remaining = remaining as u32;
    if n > remaining {
        return Err("the field holds fewer crops than requested".into());
    }
    let left = remaining - n;
    player.farm[cell].tile = if left == 0 {
        Tile::Field {
            crop: None,
            remaining: 0,
        }
    } else {
        Tile::Field {
            crop: Some(crop),
            remaining: left as u8,
        }
    };
    Ok(n)
}

/// Remove the entire crop stack from a field (C018 回転鋤 route). Returns the
/// number of goods discarded; a field without crops discards nothing. Field
/// stones (`Cell::field_stones`) are untouched. No card trigger fires.
pub fn clear_field(player: &mut Player, cell: usize) -> Result<u32> {
    field_cell(player, cell)?;
    match field_stack(player, cell) {
        None => Ok(0),
        Some((_, remaining)) => {
            let removed = remaining as u32;
            player.farm[cell].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
            Ok(removed)
        }
    }
}

/// Number of stables standing on unplanted (unfenced) farmyard cells — the
/// D072 厩舎肥料 count 「柵で囲われていない厩の数」. A stable inside a fenced
/// pasture sits on a `Tile::Pasture` cell and never counts, matching the
/// engine's existing "empty unfenced stable" placement vocabulary.
pub fn unfenced_stable_count(player: &Player) -> u32 {
    player
        .farm
        .iter()
        .filter(|c| c.stable && matches!(c.tile, Tile::Empty))
        .count() as u32
}

/// Guard shared by the field-phase yield modifications: cell indexes must
/// name plowed fields within the farmyard.
pub(crate) fn ensure_field(player: &Player, cell: usize) -> Result<()> {
    if cell >= FARM_CELLS {
        return Err("field index out of range".into());
    }
    field_cell(player, cell).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Crop, Player, Tile};

    fn player_with_field(cell: usize, crop: Option<Crop>, remaining: u8) -> Player {
        let mut p = Player::new(0, 0);
        p.farm[cell].tile = Tile::Field { crop, remaining };
        p
    }

    #[test]
    fn take_crop_moves_the_stack_good_into_the_supply() {
        let mut p = player_with_field(2, Some(Crop::Grain), 3);
        assert_eq!(take_crop(&mut p, 2).unwrap(), Good::Grain);
        assert_eq!(p.supply.grain, 1);
        assert_eq!(
            p.farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2
            }
        );
        // Last good: the field becomes plowed and unplanted.
        take_crop(&mut p, 2).unwrap();
        take_crop(&mut p, 2).unwrap();
        assert_eq!(
            p.farm[2].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        );
        assert_eq!(p.supply.grain, 3);
        assert!(take_crop(&mut p, 2).is_err());
    }

    #[test]
    fn take_crop_on_vegetables_and_empty_fields() {
        let mut p = player_with_field(0, Some(Crop::Vegetable), 1);
        assert_eq!(take_crop(&mut p, 0).unwrap(), Good::Vegetable);
        assert_eq!(p.supply.vegetable, 1);
        let empty = player_with_field(1, None, 0);
        assert!(field_stack(&empty, 1).is_none());
        let mut empty = empty;
        assert!(take_crop(&mut empty, 1).is_err());
    }

    #[test]
    fn move_crop_requires_two_or_more_and_an_empty_target() {
        let mut p = player_with_field(3, Some(Crop::Vegetable), 2);
        p.farm[4].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        assert_eq!(move_crop(&mut p, 3, 4).unwrap(), Crop::Vegetable);
        assert_eq!(
            p.farm[3].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1
            }
        );
        assert_eq!(
            p.farm[4].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1
            }
        );
        // Source now holds fewer than two.
        assert!(move_crop(&mut p, 3, 4).is_err());
        // Target already planted.
        p.farm[5].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        p.farm[3].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        assert!(move_crop(&mut p, 3, 5).is_err());
        // Target not a field at all.
        assert!(move_crop(&mut p, 3, 6).is_err());
        // Out of range.
        assert!(move_crop(&mut p, 3, FARM_CELLS).is_err());
    }

    #[test]
    fn add_crop_extends_a_matching_stack_and_fills_empty_fields() {
        // Empty field accepts any crop.
        let mut p = player_with_field(1, None, 0);
        add_crop(&mut p, 1, Crop::Vegetable).unwrap();
        assert_eq!(
            p.farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1
            }
        );
        // Same kind stacks.
        add_crop(&mut p, 1, Crop::Vegetable).unwrap();
        assert_eq!(
            p.farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 2
            }
        );
        // A different kind is rejected: a stack holds one crop kind.
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        assert!(add_crop(&mut p, 2, Crop::Vegetable).is_err());
        assert_eq!(
            p.farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3
            }
        );
        // Non-field target rejected.
        assert!(add_crop(&mut p, 7, Crop::Grain).is_err());
    }

    #[test]
    fn discard_removes_exactly_n_goods_and_rejects_shortfalls() {
        let mut p = player_with_field(2, Some(Crop::Grain), 4);
        assert_eq!(discard_crops(&mut p, 2, 3).unwrap(), 3);
        assert_eq!(
            p.farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1
            }
        );
        assert_eq!(p.supply.grain, 0, "discards never enter the supply");
        assert!(discard_crops(&mut p, 2, 3).is_err());
        assert!(discard_crops(&mut p, 2, 0).is_err());
        assert_eq!(discard_crops(&mut p, 2, 1).unwrap(), 1);
        assert_eq!(
            p.farm[2].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        );
    }

    #[test]
    fn clear_field_empties_the_stack_and_reports_the_count() {
        let mut p = player_with_field(3, Some(Crop::Vegetable), 2);
        assert_eq!(clear_field(&mut p, 3).unwrap(), 2);
        assert_eq!(
            p.farm[3].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        );
        // An empty field discards nothing and stays a plowed field.
        assert_eq!(clear_field(&mut p, 3).unwrap(), 0);
        // Non-field rejected.
        assert!(clear_field(&mut p, 8).is_err());
    }

    #[test]
    fn clear_field_leaves_field_stones_untouched() {
        let mut p = player_with_field(3, Some(Crop::Grain), 2);
        p.farm[3].field_stones = 1;
        clear_field(&mut p, 3).unwrap();
        assert_eq!(p.farm[3].field_stones, 1);
    }

    #[test]
    fn unfenced_stables_count_only_unplanted_stable_cells() {
        let mut p = Player::new(0, 0);
        assert_eq!(unfenced_stable_count(&p), 0);
        p.farm[2].stable = true;
        p.farm[3].stable = true;
        assert_eq!(unfenced_stable_count(&p), 2);
        // A stable inside a fenced pasture sits on a pasture tile.
        p.farm[4].stable = true;
        p.farm[4].tile = Tile::Pasture { id: 0 };
        assert_eq!(unfenced_stable_count(&p), 2);
    }

    #[test]
    fn operations_are_raw_state_changes_without_unintended_deltas() {
        // The no-trigger contract is structural: these functions receive only
        // a Player, so they cannot reach a card set, the event budget, or the
        // pending store. As an observable guarantee, the full player state
        // after an operation differs from the input only in supply and the
        // touched field.
        let mut p = player_with_field(2, Some(Crop::Grain), 3);
        p.played_cards.push("D109".into());
        let before = p.clone();
        take_crop(&mut p, 2).unwrap();
        let mut expected = before.clone();
        expected.supply.grain += 1;
        expected.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        assert_eq!(p, expected, "only supply and the touched field changed");
    }
}
