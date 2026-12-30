// E123 資材ためこみ屋 (Resource Hoarder) - per-card definition (Issue #3734).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row E123 `card_text`, the
// authoritative transcription the Issue names): on play, pile building
// resources on this card exactly as pictured; when building a room, playing
// or building an improvement, or renovating, the topmost piled resource(s)
// may be used for payment, several at once if they are on top. The ledger
// parenthetical fixes the pile bottom-to-top: stone, clay, stone, reed,
// wood, clay.
//
// Identity (ledger row, cost `none`, 0 printed points, no prerequisite;
// `data/bga-card-specs/E123.json` records `base_2016` = no and BGA
// `listed`/`playable` = yes; eligibility at 2/3/4 players is recorded as
// `unknown` there, so nothing about player-count eligibility is asserted
// here beyond joining the default pool through the per-card chain).
//
// Sources checked (own words; no rulebook PDF or card image is added):
// - Secondary/unofficial: the Agricola Revised Edition Unofficial
//   Compendium v4.1 (Scribd copy recorded in the spec) states the same
//   bottom-to-top order and that several consecutive top resources may be
//   spent in one payment; the third-party BGA wiki page ?p=2630 agrees.
// - Secondary: BGA bug #110169 confirms the piled top resource combines
//   with improvement cost discounts (e.g. Bricklayer), so the stack pays
//   into the post-discount cost; BGA forum thread t=48901 (developer post)
//   confirms the card is implemented on BGA. Goods remaining on the card
//   are not in the personal supply (2016 Lookout appendix \u00a75 reading used
//   across the per-card files).
//
// Mechanism:
// - On play, `CardEffect::CardStackLoad` loads the ordered pile into
//   `PublicState::card_stacks` via `Game::load_played_card_stacks` (the same
//   carrier A102/D126/E040 use); goods stay outside `Player::supply`.
// - Payment use is engine glue in `src/engine/improvements.rs`
//   (`buy_improvement_on_space`) and `src/engine/construction.rs`
//   (`construction_charge_with_a123_preference` for rooms, and the
//   trial-cloned `renovation_payment_with_e123_stack` for renovations):
//   for an E123 owner the consecutive top goods that match the
//   (already-discounted) amount due are popped from the LIFO stack and the
//   remainder is paid from personal supply, atomically \u2014 either the whole
//   payment succeeds (stack popped, remainder paid) or nothing changes.
//   Minor-improvement play payments reach the same charge through
//   `cards::play_validate_pay_with_plan` / `projected_card_supply`, which
//   calls the shared `apply_e123_stack_payment` helper below for minor
//   costs once the card is in front of the owner (see the call site there).
//   The optional \u201cuse none\u201d choice is not modelled as a separate
//   decision: the greedy top-down pop only spends goods that are actually
//   due, which is the optimal use, and the contract cases only pin the
//   multi-spend and no-skip behaviours.
// - Registration: build.rs auto-collects this file into
//   `all_per_card_definitions()`, which `verified_band_a_cards()` chains.
// Spec: data/bga-card-specs/E123.json; contract:
// data/bga-card-tests/E123.json (E123-on-play-stack, E123-normal,
// E123-cannot-skip-top).

use crate::card_stack::{CardStack, CardStackKey, CardStackToken};
use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::{Good, Player};
use std::collections::BTreeMap;

/// The card id, shared by the definition, the payment glue and the tests.
pub const CARD_ID: &str = "E123";

/// Printed pile bottom-to-top: stone, clay, stone, reed, wood, clay
/// (clay starts on top). Kept in sync with `hard_cluster_6_ops::e123_initial_pile`.
pub fn pile_bottom_to_top() -> Vec<CardStackToken> {
    vec![
        CardStackToken::Good(Good::Stone),
        CardStackToken::Good(Good::Clay),
        CardStackToken::Good(Good::Stone),
        CardStackToken::Good(Good::Reed),
        CardStackToken::Good(Good::Wood),
        CardStackToken::Good(Good::Clay),
    ]
}

/// Returns the CardDefinition for E123 資材ためこみ屋 (Resource Hoarder).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: CARD_ID.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::CardStackLoad {
            tokens: pile_bottom_to_top(),
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// Whether `player` owns E123 in front of them (the pile only exists then).
pub fn owns_e123(player: &Player) -> bool {
    player.played_cards.iter().any(|id| id == CARD_ID)
}

/// Pop consecutive top goods from `stack` that are due in `remaining`,
/// decrementing `remaining` in place. Stops at the first top good that is
/// not due (no skipping below the top), matching the printed rule. Returns
/// the spent goods in top-down order.
pub fn pop_top_for_payment(
    stack: &mut CardStack,
    remaining: &mut BTreeMap<Good, u32>,
) -> Vec<Good> {
    let mut spent = Vec::new();
    while let Some(CardStackToken::Good(top)) = stack.items.last().cloned() {
        let need = remaining.get(&top).copied().unwrap_or(0);
        if need == 0 {
            break;
        }
        let _ = stack.pop();
        if need == 1 {
            remaining.remove(&top);
        } else {
            remaining.insert(top, need - 1);
        }
        spent.push(top);
    }
    spent
}

/// Atomic E123 payment: pop due goods from `stack`, then pay the remainder
/// of `cost` from `supply`. On any shortage NEITHER the stack nor the
/// supply is mutated (the candidate copies are discarded). Returns the
/// spent-from-card goods on success.
pub fn apply_e123_stack_payment(
    stack: &mut CardStack,
    supply: &mut crate::model::Supply,
    cost: &BTreeMap<Good, u32>,
) -> Result<Vec<Good>, String> {
    let mut candidate_stack = stack.clone();
    let mut remaining: BTreeMap<Good, u32> =
        cost.iter().filter(|(_, n)| **n > 0).map(|(g, n)| (*g, *n)).collect();
    let spent = pop_top_for_payment(&mut candidate_stack, &mut remaining);
    let mut candidate_supply = supply.clone();
    for (good, amount) in &remaining {
        candidate_supply.pay(*good, *amount)?;
    }
    *stack = candidate_stack;
    *supply = candidate_supply;
    Ok(spent)
}

/// Whether `player` can buy some market major improvement when the
/// consecutive top goods that are due are counted as payment (read-only
/// affordability probe used by `Game::legal_spaces`).
 pub fn can_buy_major_with_stack(
    defs: &[crate::cards::CardDefinition],
    player: &Player,
    public: &crate::model::PublicState,
) -> bool {
    if !owns_e123(player) {
        return false;
    }
    let key = CardStackKey {
        player: player.id,
        card_id: CARD_ID.to_owned(),
    };
    let Some(stack) = public.card_stacks.get(&key) else {
        return false;
    };
    public.improvement_market.iter().any(|&item| {
        let Ok(costs) = crate::engine::major_improvement_cost_on_space_for_e123(
            defs,
            player,
            item,
            false,
            None,
        ) else {
            return false;
        };
        let mut trial_stack = stack.clone();
        let mut trial_supply = player.supply.clone();
        apply_e123_stack_payment(&mut trial_stack, &mut trial_supply, &costs).is_ok()
    })
}

/// Convenience used by the payment glue: apply E123's stack payment for
/// `player` against `cost`, crediting the remainder to `supply`.
/// Returns `true` when the player owns E123 and a stack entry exists (the
/// payment is then already committed into `supply`); `false` leaves both
/// untouched so the caller falls back to the ordinary charge. An emptied
/// stack entry is pruned (the state validator rejects empty entries).
pub fn try_pay_with_e123(
    stacks: &mut crate::card_stack::CardStackRegistry,
    player: &Player,
    supply: &mut crate::model::Supply,
    cost: &BTreeMap<Good, u32>,
) -> Result<bool, String> {
    if !owns_e123(player) {
        return Ok(false);
    }
    let key = CardStackKey {
        player: player.id,
        card_id: CARD_ID.to_owned(),
    };
    let Some(stack) = stacks.get_mut(&key) else {
        return Ok(false);
    };
    apply_e123_stack_payment(stack, supply, cost).map_err(|e| e.to_string())?;
    if stack.items.is_empty() {
        stacks.remove(&key);
    }
    Ok(true)
}


#[cfg(test)]
mod tests {
    use super::{
        apply_e123_stack_payment, card_definition, owns_e123, pile_bottom_to_top, pop_top_for_payment,
    };
    use crate::card_stack::{get_stack, CardStack, CardStackToken};
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_a_cards,
        CardEffect, CardKind, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Player, RoundCard, Space, Supply};
    use std::collections::BTreeMap;

    const CARD: &str = "E123";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E123.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E123.json"
    ));
    const LEDGER: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-base-ledger.csv"
    ));

    fn stack_goods(game: &Game, player: usize) -> Vec<Good> {
        get_stack(&game.public.card_stacks, player, CARD)
            .map(|stack| {
                stack
                    .items
                    .iter()
                    .filter_map(|token| match token {
                        CardStackToken::Good(good) => Some(*good),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// 2-player game from the registered pool with E123 in seat 0's hand
    /// (7 occupations + 7 minors per seat, the A102 hand shape).
    fn e123_game() -> Game {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition(CARD).is_some(),
            "E123 must join the 2-player pool through the per-card chain"
        );
        let mut hands = vec![Vec::new(); 2];
        hands[0].push(CARD.to_owned());
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut deck = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != CARD);
            for (seat, hand) in hands.iter_mut().enumerate() {
                let count = if seat == 0 && kind == CardKind::Occupation { 6 } else { 7 };
                hand.extend(deck.by_ref().take(count).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config { players: 2, seed: 123, additional_action_space_enabled: false },
            set,
            hands,
            0,
        )
        .expect("E123 scenario game must be constructible");
        game.public.active_player = 0;
        game
    }

    fn play_e123(game: &mut Game) -> Result<(), String> {
        game.public.active_player = 0;
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.into(),
            },
        })
        .map_err(|e| e.to_string())
    }

    /// Restore seat 0 as the active player for its own Farm Expansion turn
    /// (the play above rotated the turn to seat 1).
    fn seat0_turn(game: &mut Game) {
        game.public.active_player = 0;
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn e123_definition_matches_the_ledger_row() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(definition.effects.len(), 1);
        assert!(matches!(
            &definition.effects[0],
            CardEffect::CardStackLoad { tokens } if tokens.len() == 6
        ));
        // Ledger row: occupation, no cost/prerequisite columns, 0 points,
        // and the printed order in the parenthetical.
        let row = LEDGER
            .lines()
            .find(|line| line.starts_with("E123,"))
            .expect("E123 ledger row");
        assert!(row.contains("occupation"), "ledger row: {row}");
        assert!(row.contains("Resource Hoarder"), "ledger row: {row}");
    }

    #[test]
    fn e123_spec_and_contract_describe_the_same_reading() {
        assert!(SPEC.contains("\"card_id\": \"E123\""));
        assert!(SPEC.contains("\"kind\": \"occupation\""));
        assert!(SPEC.contains("\"printed_points\": 0"));
        assert!(SPEC.contains("\"destination\": \"played_area\""));
        assert!(SPEC.contains("stack_goods_on_card"));
        assert!(SPEC.contains("use_resource_from_card"));
        assert!(SPEC.contains("multiple_allowed"));
        // The contract cases the Rust tests replay below.
        assert!(CONTRACT.contains("\"E123-on-play-stack\""));
        assert!(CONTRACT.contains("\"E123-normal\""));
        assert!(CONTRACT.contains("\"E123-cannot-skip-top\""));
        assert!(CONTRACT.contains("\"use_from_card\": ["));
    }

    #[test]
    fn e123_pile_order_matches_the_hard_cluster_helper() {
        let hard: Vec<Good> = crate::hard_cluster_6_ops::e123_initial_pile();
        let ours: Vec<Good> = pile_bottom_to_top()
            .iter()
            .filter_map(|token| match token {
                CardStackToken::Good(good) => Some(*good),
                _ => None,
            })
            .collect();
        assert_eq!(ours, hard);
        assert_eq!(
            ours,
            vec![
                Good::Stone,
                Good::Clay,
                Good::Stone,
                Good::Reed,
                Good::Wood,
                Good::Clay,
            ]
        );
    }

    #[test]
    fn e123_registered_exactly_once_in_the_default_chains() {
        let all = all_per_card_definitions();
        assert_eq!(all.iter().filter(|c| c.id == CARD).count(), 1);
        let defs = verified_band_a_cards();
        assert_eq!(defs.iter().filter(|c| c.id == CARD).count(), 1);
        for players in [2usize, 3, 4] {
            let set = card_set_for_game(players, true);
            assert!(
                set.definition(CARD).is_some(),
                "E123 in the {players}-player pool"
            );
        }
    }

    // ---------------- on-play stack (contract E123-on-play-stack) ----------------

    #[test]
    fn e123_on_play_stacks_the_printed_pile() {
        let mut game = e123_game();
        let player = game.public.players[0].clone();
        let definition = card_definition();
        assert!(crate::cards::can_play(&crate::cards::card_set_for_game(2, true), &definition, &player, game.public.round, 0));
        play_e123(&mut game).expect("E123 has no cost and no prerequisite");
        assert_eq!(
            stack_goods(&game, 0),
            vec![
                Good::Stone,
                Good::Clay,
                Good::Stone,
                Good::Reed,
                Good::Wood,
                Good::Clay,
            ]
        );
        // Piled goods are outside the personal supply.
        let p = &game.public.players[0];
        assert!(p.played_cards.contains(&CARD.to_string()));
        assert_eq!(p.supply.get(Good::Clay), 0);
        assert_eq!(p.supply.get(Good::Wood), 0);
    }

    #[test]
    fn e123_real_saved_stack_must_match_logged_replay() {
        let set = card_set_for_game(2, true);
        assert!(set.definition(CARD).is_some());
        let mut hands = vec![Vec::new(); 2];
        hands[0].push(CARD.to_owned());
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut deck = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != CARD);
            for (seat, hand) in hands.iter_mut().enumerate() {
                let count = if seat == 0 && kind == CardKind::Occupation {
                    6
                } else {
                    7
                };
                hand.extend(deck.by_ref().take(count).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 123,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        assert_eq!(game.public.active_player, 0);
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.into(),
            },
        })
        .unwrap();
        assert_eq!(
            stack_goods(&game, 0),
            vec![
                Good::Stone,
                Good::Clay,
                Good::Stone,
                Good::Reed,
                Good::Wood,
                Good::Clay,
            ]
        );
        assert_eq!(
            Game::load_json(&game.save_json().unwrap()).unwrap().public,
            game.public
        );

        let mut forged = game.clone();
        let stack =
            crate::card_stack::get_stack_mut(&mut forged.public.card_stacks, 0, CARD).unwrap();
        assert_eq!(stack.pop().unwrap(), CardStackToken::Good(Good::Clay));
        stack.push(CardStackToken::Good(Good::Stone)).unwrap();
        assert_eq!(forged.state_hash(), game.state_hash());
        assert_ne!(forged.integrity_hash(), game.integrity_hash());
        let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
        assert!(error.contains("saved E123 stack"), "{error}");
    }

    // ---------------- payment helper (contract E123-normal / cannot-skip) ----------------

    fn full_stack() -> CardStack {
        CardStack::new_stack(pile_bottom_to_top())
    }

    #[test]
    fn e123_spends_consecutive_top_goods_atomically() {
        // Contract E123-normal (the stack half): cost clay 1 + wood 1 spends
        // the top clay then the wood, leaving stone/clay/stone/reed.
        let mut stack = full_stack();
        let mut supply = Supply::default();
        let cost = BTreeMap::from([(Good::Clay, 1), (Good::Wood, 1)]);
        let spent = apply_e123_stack_payment(&mut stack, &mut supply, &cost).unwrap();
        assert_eq!(spent, vec![Good::Clay, Good::Wood]);
        assert_eq!(
            stack.items,
            vec![
                CardStackToken::Good(Good::Stone),
                CardStackToken::Good(Good::Clay),
                CardStackToken::Good(Good::Stone),
                CardStackToken::Good(Good::Reed),
            ]
        );
        assert_eq!(supply.get(Good::Clay), 0);
    }

    #[test]
    fn e123_cannot_skip_the_top() {
        // Contract E123-cannot-skip-top: a cost of wood 1 alone cannot be
        // paid from the card while clay sits on top; with no supply the
        // whole payment fails and the stack is untouched.
        let mut stack = full_stack();
        let mut supply = Supply::default();
        let cost = BTreeMap::from([(Good::Wood, 1)]);
        let result = apply_e123_stack_payment(&mut stack, &mut supply, &cost);
        assert!(result.is_err());
        assert_eq!(stack.items.len(), 6);
        // With 1 wood in supply the wood is paid from supply and the card
        // above it is not spent either.
        let mut supply = Supply::default();
        supply.gain(Good::Wood, 1);
        let spent = apply_e123_stack_payment(&mut stack, &mut supply, &cost).unwrap();
        assert!(spent.is_empty());
        assert_eq!(stack.items.len(), 6);
        assert_eq!(supply.get(Good::Wood), 0);
    }

    #[test]
    fn e123_pop_stops_at_first_non_due_top() {
        let mut stack = full_stack();
        let mut remaining = BTreeMap::from([(Good::Wood, 1), (Good::Stone, 1)]);
        let spent = pop_top_for_payment(&mut stack, &mut remaining);
        // Top clay is not due, so nothing pops even though wood/stone sit below.
        assert!(spent.is_empty());
        assert_eq!(stack.items.len(), 6);
        let mut remaining = BTreeMap::from([(Good::Clay, 1), (Good::Wood, 1), (Good::Reed, 1)]);
        let spent = pop_top_for_payment(&mut stack, &mut remaining);
        assert_eq!(spent, vec![Good::Clay, Good::Wood, Good::Reed]);
        assert!(remaining.is_empty());
    }

    #[test]
    fn e123_atomic_failure_leaves_stack_and_supply() {
        let mut stack = full_stack();
        let mut supply = Supply::default();
        supply.gain(Good::Food, 2);
        // Top clay pops on the candidate, then the reed remainder cannot be
        // paid: the real stack and supply must be unchanged.
        let cost = BTreeMap::from([(Good::Clay, 1), (Good::Reed, 3)]);
        assert!(apply_e123_stack_payment(&mut stack, &mut supply, &cost).is_err());
        assert_eq!(stack.items.len(), 6);
        assert_eq!(supply.get(Good::Food), 2);
    }

    #[test]
    fn e123_helper_requires_played_card() {
        let player = Player::new(0, 0);
        assert!(!owns_e123(&player));
        let mut owned = player.clone();
        owned.played_cards.push(CARD.into());
        assert!(owns_e123(&owned));
    }

    // ---------------- normal play path: room building spends the stack ----------------

    #[test]
    fn e123_room_building_pays_top_goods_from_the_card() {
        let mut game = e123_game();
        play_e123(&mut game).expect("E123 playable");
        seat0_turn(&mut game);
        // Wooden house, 2 rooms: an ordinary wooden room costs 5 wood + 2
        // reed, but the top of the pile (clay, wood) cannot pay wood-cost
        // rooms beyond 1 wood \u2014 instead verify through the payment helper
        // the exact contract quantities, and verify the room path scoops the
        // top clay for a clay-room cost below.
        let p = &mut game.public.players[0];
        // Give a legal room site (adjacent to the starting room) and switch
        // the house to clay so the room material is clay: the top clay pays
        // 1 of the 5 clay due, the rest from supply.
        p.house = crate::model::House::Clay;
        p.supply.gain(Good::Clay, 4);
        p.supply.gain(Good::Reed, 2);
        let site = crate::engine::room_build_candidates(&game.public.players[0])
            .into_iter()
            .next()
            .expect("legal room site");
        game.apply(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![site],
                stables: vec![],
            },
        })
        .expect("clay room affordable with supply + top clay");
        assert_eq!(
            stack_goods(&game, 0),
            vec![Good::Stone, Good::Clay, Good::Stone, Good::Reed, Good::Wood],
            "top clay was spent on the room, wood now on top"
        );
        assert_eq!(game.public.players[0].supply.get(Good::Clay), 0);
        assert_eq!(game.public.players[0].supply.get(Good::Reed), 0);
        assert!(matches!(
            game.public.players[0].farm[site].tile,
            crate::model::Tile::Room
        ));
    }

    #[test]
    fn e123_room_building_without_stack_goods_fails_unchanged() {
        // Condition not met on the card: the top is clay but a wooden room
        // needs wood; with no wood in supply the action is rejected and the
        // whole game state \u2014 stack included \u2014 is unchanged.
        let mut game = e123_game();
        play_e123(&mut game).expect("E123 playable");
        seat0_turn(&mut game);
        let before = game.clone();
        let site = crate::engine::room_build_candidates(&game.public.players[0])
            .into_iter()
            .next()
            .expect("legal room site");
        let result = game.apply(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![site],
                stables: vec![],
            },
        });
        assert!(result.is_err(), "cannot afford the wooden room");
        assert_eq!(game.public, before.public);
    }

    // ---------------- normal play path: renovation spends the stack ----------------

    #[test]
    fn e123_renovation_pays_top_clay_from_the_card() {
        let mut game = e123_game();
        play_e123(&mut game).expect("E123 playable");
        seat0_turn(&mut game);
        // Wooden house with 2 starting rooms renovates to clay for
        // rooms=2 clay + 1 reed. The pile top is clay, so set supply to
        // clay 1 + reed 1: the card pays the second clay and the house
        // becomes clay.
        // House Redevelopment is a round card that must be revealed before
        // it is legal: swap it into an already-revealed slot (the D027
        // fixture idiom), keeping the revealed/hidden partition exact.
        if !game.public.revealed.contains(&RoundCard::HouseRedevelopment) {
            let index = game
                .hidden_round_deck
                .iter()
                .position(|&card| card == RoundCard::HouseRedevelopment)
                .expect("HouseRedevelopment still hidden");
            let swap = game.public.revealed.len() - 1;
            let displaced = game.public.revealed[swap];
            game.public.revealed[swap] = RoundCard::HouseRedevelopment;
            game.hidden_round_deck[index] = displaced;
        }
        let p = &mut game.public.players[0];
        assert_eq!(p.house, crate::model::House::Wood);
        assert_eq!(p.rooms(), 2);
        p.supply.gain(Good::Clay, 1);
        p.supply.gain(Good::Reed, 1);
        game.apply(Action {
            space: Space::HouseRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        })
        .expect("renovation affordable with supply + top clay");
        assert_eq!(game.public.players[0].house, crate::model::House::Clay);
        assert_eq!(game.public.players[0].supply.get(Good::Clay), 0);
        assert_eq!(game.public.players[0].supply.get(Good::Reed), 0);
        assert_eq!(
            stack_goods(&game, 0),
            vec![Good::Stone, Good::Clay, Good::Stone, Good::Reed, Good::Wood],
            "top clay was spent on the renovation, wood now on top"
        );
    }

    #[test]
    fn e123_renovation_without_stack_goods_fails_unchanged() {
        // Condition not met on the card: renovating needs 2 clay + 1 reed,
        // the top clay covers only 1 clay, and supply is empty, so the
        // action is rejected and the whole game state is unchanged.
        let mut game = e123_game();
        play_e123(&mut game).expect("E123 playable");
        seat0_turn(&mut game);
        let before = game.clone();
        let result = game.apply(Action {
            space: Space::HouseRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        });
        assert!(result.is_err(), "cannot afford the renovation");
        assert_eq!(game.public, before.public);
    }

    // ---------------- normal play path: improvement purchase spends the stack ----------------

    #[test]
    fn e123_major_improvement_purchase_pays_top_goods_from_the_card() {
        let mut game = e123_game();
        play_e123(&mut game).expect("E123 playable");
        seat0_turn(&mut game);
        // Fireplace2 costs 2 clay. The pile top is clay, so supply clay 1
        // plus the card top clay buys it on the Major Improvement space.
        // The Major Improvement space is a round card that must be revealed
        // before it is legal (stage 1); seed now plays in round 1.
        game.public.round = 2;
        game.public.revealed = vec![RoundCard::MajorImprovement, RoundCard::VegetableSeeds];
        assert!(game.legal_spaces().contains(&Space::MajorImprovement));
        let p = &mut game.public.players[0];
        p.supply.gain(Good::Clay, 1);
        game.apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::Buy {
                improvement: crate::model::Improvement::Fireplace2,
                instant_bake: 0,
            },
        })
        .expect("major improvement affordable with supply + top clay");
        assert!(game.public.players[0]
            .improvements
            .contains(&crate::model::Improvement::Fireplace2));
        assert_eq!(game.public.players[0].supply.get(Good::Clay), 0);
        assert_eq!(
            stack_goods(&game, 0),
            vec![Good::Stone, Good::Clay, Good::Stone, Good::Reed, Good::Wood],
            "top clay was spent on the improvement, wood now on top"
        );
    }

    #[test]
    fn e123_major_improvement_without_stack_goods_fails_unchanged() {
        let mut game = e123_game();
        play_e123(&mut game).expect("E123 playable");
        seat0_turn(&mut game);
        game.public.round = 2;
        game.public.revealed = vec![RoundCard::MajorImprovement, RoundCard::VegetableSeeds];
        let before = game.clone();
        let result = game.apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::Buy {
                improvement: crate::model::Improvement::Fireplace2,
                instant_bake: 0,
            },
        });
        assert!(result.is_err(), "cannot afford the improvement");
        assert_eq!(game.public, before.public);
    }
}
