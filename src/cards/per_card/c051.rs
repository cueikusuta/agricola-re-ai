// C051 漁網 (Fishing Net) - per-card definition (Issue #3718).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Authority: `data/bga-card-base-ledger.csv` row C051 `card_text`:
//   「他のプレイヤーは累積スペース「漁」を使用するたび、その前にあなたに食料1を
//   支払わなければならない。そうした場合、そのラウンドの帰宅フェイズに「漁」に
//   食料2を置く。」
//
// Identity (ledger row C051 and `data/bga-card-specs/C051.json`): minor
// improvement, cost 1 reed, no prerequisite, 1 printed point, stays in the
// played area. Eligible for 2, 3 and 4 players.
//
// Rulings applied (recorded in docs/rule-decisions.md, 2026-12-26 entry):
// - Toll: another player must pay the owner 1 food BEFORE using Fishing. If
//   they cannot pay, Fishing is not usable (`TaxFailurePolicy::Illegal`). The
//   owner's own use pays nothing. Sources: Unofficial Compendium v4.1 (C051
//   entry, non-official) and the BGA wiki https://agricola.cloudfree.jp/?p=3038
//   (non-official, third-party card page).
// - Refill: in the returning home phase of a round in which the toll was paid,
//   2 food from the GENERAL SUPPLY is placed on Fishing. Source: BGA Bug
//   #55062, developer (Tisaac) reply, non-official forum answer
//   https://br.boardgamearena.com/bug?id=55062 .
// - Once per round: the refill happens once per round even if several other
//   players paid the toll. This follows the singular 「そうした場合」 and the
//   spec's once_per_round frequency. No primary ruling for the multi-payer case
//   was found; it is recorded as an open interpretation in the spec.
//
// Mechanism: the same shape as B138 (森の守護者). The printed effects are not
// a `CardEffect`, so `effects` stays empty (no new generic variant). The live
// rule lives in this module and is wired at:
// - the space availability gates in `engine.rs` (`available_spaces`, the
//   legal-share list and the share gate), so a non-owner who cannot pay cannot
//   take Fishing;
// - the worker placement collection in `engine/work.rs` (Fishing arm), before
//   the accumulated food is taken;
// - the night placement in `engine.rs::apply_before_work_phase_worker_placement`;
// - the returning-home entry in `engine.rs::run_returning_home_stages`, which
//   performs the refill.
// The round-scoped fact "a toll was paid this round" is kept in
// `PublicState::card_uses` under `TOLL_PAID_KEY`. That ledger is cleared at each
// round start, so it survives until the returning home phase. No new serialized
// field is added. The refill consumes the key, so re-entering the returning
// home stages cannot refill twice.
//
// Registration: `build.rs` auto-collects this file into
// `all_per_card_definitions()`, and `verified_band_c_cards()` chains every
// `C` id, so C051 enters the registered pools once.
//
// Spec: `data/bga-card-specs/C051.json`, test contract: `data/bga-card-tests/C051.json`.

use crate::cards::{CardDefinition, CardKind, CardSet, PostPlayDestination};
use crate::model::{Good, Player, PublicState, Space};
use crate::player_targeting::{apply_space_use_tax, SpaceUseTax, TaxFailurePolicy};

const CARD_ID: &str = "C051";
const TOLL_FOOD: u32 = 1;
const REFILL_FOOD: u32 = 2;
/// Round-scoped key in `PublicState::card_uses` recording that a non-owner
/// paid the Fishing toll this round. It is not a use limit: C051 has no
/// `use_limit`, so no limit lookup can read this key.
const TOLL_PAID_KEY: &str = "C051:fishing_toll_paid";

/// Returns the `CardDefinition` for C051 漁網 (Fishing Net).
///
/// Minor improvement, cost 1 reed, no prerequisite, 1 printed point, and the
/// played-area destination. The toll and the refill are applied at the engine
/// sites listed in the file header, so the effect vector stays empty by design.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: CARD_ID.to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Reed, 1)],
        points: 1,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn owns_c051(player: &Player) -> bool {
    player.played_cards.iter().any(|id| id == CARD_ID)
}

/// Seats other than `actor` that own C051, in seat order.
fn other_c051_owners(public: &PublicState, actor: usize) -> Vec<usize> {
    public
        .players
        .iter()
        .enumerate()
        .filter(|(seat, player)| *seat != actor && owns_c051(player))
        .map(|(seat, _)| seat)
        .collect()
}

fn toll_for_owner(owner: usize) -> SpaceUseTax {
    SpaceUseTax {
        owner,
        cost: vec![(Good::Food, TOLL_FOOD)],
        if_cannot_pay: TaxFailurePolicy::Illegal,
    }
}

/// Total food `actor` must pay before using `space` under C051.
///
/// Returns `0` when the card set is disabled, `space` is not Fishing, the
/// actor index is invalid, or no other player owns C051. Otherwise one food
/// per other C051 owner.
pub(crate) fn required_food_toll(
    card_set: &CardSet,
    public: &PublicState,
    actor: usize,
    space: Space,
) -> u32 {
    if !card_set.enabled() || space != Space::Fishing || actor >= public.players.len() {
        return 0;
    }
    let count = other_c051_owners(public, actor).len();
    u32::try_from(count)
        .unwrap_or(u32::MAX)
        .saturating_mul(TOLL_FOOD)
}

/// Whether `actor` may place on and collect `space` under C051.
///
/// A non-owner who cannot pay the mandatory pre-use toll may not use Fishing
/// (`TaxFailurePolicy::Illegal`). Every other space, and the owner's own use,
/// is unaffected.
pub(crate) fn can_use_space(
    card_set: &CardSet,
    public: &PublicState,
    actor: usize,
    space: Space,
) -> bool {
    let required = required_food_toll(card_set, public, actor, space);
    if required == 0 {
        return true;
    }
    public.players[actor].supply.get(Good::Food) >= required
}

/// Collect the mandatory C051 toll from `actor` to every other C051 owner when
/// `actor` is about to use Fishing.
///
/// Runs atomically BEFORE the accumulated food is taken. Returns `Ok(true)`
/// when a toll was paid, `Ok(false)` when no toll applies, and `Err(...)`
/// (with zero state mutation) when `actor` cannot pay. A successful payment
/// records the round-scoped `TOLL_PAID_KEY` fact for the returning home refill.
pub(crate) fn collect_toll_before_using(
    card_set: &CardSet,
    public: &mut PublicState,
    actor: usize,
    space: Space,
) -> Result<bool, String> {
    let required = required_food_toll(card_set, public, actor, space);
    if required == 0 {
        return Ok(false);
    }
    let owners = other_c051_owners(public, actor);
    // Pre-check affordability and recipient overflow BEFORE any mutation.
    if public.players[actor].supply.get(Good::Food) < required {
        return Err(format!(
            "C051 Fishing Net requires {required} food before using Fishing"
        ));
    }
    for &owner in &owners {
        if public.players[owner]
            .supply
            .get(Good::Food)
            .checked_add(TOLL_FOOD)
            .is_none()
        {
            return Err("C051 Fishing Net toll would overflow owner's food supply".into());
        }
    }
    let mut paid = false;
    for owner in owners {
        if apply_space_use_tax(public, actor, &toll_for_owner(owner))? {
            paid = true;
        }
    }
    if paid {
        let count = public.card_uses.entry(TOLL_PAID_KEY.to_owned()).or_insert(0);
        *count = count.saturating_add(1);
    }
    Ok(paid)
}

/// Returning home refill for C051: when a toll was paid this round, place 2
/// food from the general supply onto Fishing, once per round.
///
/// Consumes `TOLL_PAID_KEY`, so calling it again in the same round is a
/// no-op. Returns `true` when food was placed.
pub(crate) fn return_home_refill(public: &mut PublicState) -> bool {
    if public.card_uses.remove(TOLL_PAID_KEY).is_none() {
        return false;
    }
    let stock = public.accumulations.entry(Space::Fishing).or_insert(0);
    *stock = stock.saturating_add(REFILL_FOOD);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{card_set_for_game, CardKind as Kind};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game};

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C051.json"
    ));

    fn make_hands(set: &CardSet, players: usize, preferred: &[(usize, &str)]) -> Vec<Vec<String>> {
        let mut hands = vec![Vec::new(); players];
        let mut used = std::collections::BTreeSet::new();
        for &(seat, card_id) in preferred {
            assert!(
                set.definition(card_id).is_some(),
                "expected {card_id} in card set"
            );
            hands[seat].push(card_id.to_owned());
            used.insert(card_id.to_owned());
        }
        for kind in [Kind::Occupation, Kind::MinorImprovement] {
            let pool: Vec<String> = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !used.contains(&card.id))
                .map(|card| card.id.clone())
                .collect();
            let mut pool_iter = pool.into_iter();
            for (seat, hand) in hands.iter_mut().enumerate() {
                let current = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|c| c.kind == kind))
                    .count();
                let needed = 7usize.saturating_sub(current);
                let added: Vec<String> = pool_iter.by_ref().take(needed).collect();
                assert_eq!(
                    added.len(),
                    needed,
                    "not enough {kind:?} cards for seat {seat}"
                );
                hand.extend(added);
            }
        }
        hands
    }

    /// A 3-player game where `owner` already has C051 in the played area.
    fn game_with_c051_already_played(players: usize, owner: usize, seed: u64) -> Game {
        let set = card_set_for_game(players, true);
        assert!(set.definition(CARD_ID).is_some());
        let hands = make_hands(&set, players, &[(owner, CARD_ID)]);
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players,
                seed,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("3p game with C051 assigned to owner");
        let owner_state = &mut game.public.players[owner];
        owner_state.played_cards.retain(|id| id != CARD_ID);
        game.cards.hands[owner].retain(|id| id != CARD_ID);
        game.cards.undealt.retain(|id| id != CARD_ID);
        game.public.players[owner]
            .played_cards
            .push(CARD_ID.to_owned());
        // The card is now in the played area, so its printed points must be
        // reflected in the cached card score to satisfy validate_card_points.
        game.public.players[owner].card_points += 1;
        game
    }

    #[test]
    fn c051_definition_matches_the_printed_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD_ID);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Reed, 1)]);
        assert_eq!(definition.points, 1);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert!(
            definition.effects.is_empty(),
            "the toll and refill are applied at the engine sites"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C051 spec JSON");
        assert_eq!(spec["card_id"], CARD_ID);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["cost"][0]["good"], "reed");
        assert_eq!(spec["play"]["cost"][0]["amount"], 1);
        assert_eq!(spec["play"]["printed_points"], 1);
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["implementation_status"], "tested");
        assert!(spec["review"]["unresolved_fields"]
            .as_array()
            .is_some_and(Vec::is_empty));
    }

    #[test]
    fn c051_toll_applies_only_to_non_owners_on_fishing() {
        let mut game = game_with_c051_already_played(3, 0, 5101);
        game.public.players[0].supply.set(Good::Food, 0);
        game.public.players[1].supply.set(Good::Food, 1);
        game.public.players[2].supply.set(Good::Food, 0);
        let set = game.card_set.clone();
        let public = game.public.clone();

        // Non-owner paying 1 food: allowed on Fishing.
        assert_eq!(required_food_toll(&set, &public, 1, Space::Fishing), 1);
        assert!(can_use_space(&set, &public, 1, Space::Fishing));
        // Owner: no toll.
        assert_eq!(required_food_toll(&set, &public, 0, Space::Fishing), 0);
        assert!(can_use_space(&set, &public, 0, Space::Fishing));
        // Other accumulation spaces: no toll.
        assert_eq!(required_food_toll(&set, &public, 1, Space::ReedBank), 0);
        assert!(can_use_space(&set, &public, 2, Space::ReedBank));
        // Non-owner with 0 food: may not use Fishing.
        assert!(!can_use_space(&set, &public, 2, Space::Fishing));
    }

    #[test]
    fn c051_non_owner_pays_one_food_before_fishing_and_flags_the_round() {
        let mut game = game_with_c051_already_played(3, 0, 5102);
        game.public.active_player = 1;
        game.public.players[0].supply.set(Good::Food, 0);
        game.public.players[1].supply.set(Good::Food, 3);
        game.public.accumulations.insert(Space::Fishing, 2);

        assert!(game.available_spaces().contains(&Space::Fishing));
        assert!(game.legal_spaces().contains(&Space::Fishing));
        game.apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("non-owner with 3 food pays 1 food and takes 2 food from Fishing");

        // Owner receives the toll; the non-owner pays 1 and takes 2.
        assert_eq!(game.public.players[0].supply.get(Good::Food), 1);
        assert_eq!(game.public.players[1].supply.get(Good::Food), 4);
        assert!(!game.public.accumulations.contains_key(&Space::Fishing));
        assert_eq!(
            game.public.card_uses.get(TOLL_PAID_KEY).copied(),
            Some(1),
            "the toll is recorded for the returning home refill"
        );
        game.validate().expect("valid game after C051 toll");
    }

    #[test]
    fn c051_owner_uses_fishing_without_toll_or_refill() {
        let mut game = game_with_c051_already_played(3, 0, 5103);
        game.public.active_player = 0;
        game.public.players[0].supply.set(Good::Food, 0);
        game.public.accumulations.insert(Space::Fishing, 2);

        assert!(game.available_spaces().contains(&Space::Fishing));
        game.apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("owner uses Fishing without paying a toll");
        assert_eq!(game.public.players[0].supply.get(Good::Food), 2);
        assert!(!game.public.card_uses.contains_key(TOLL_PAID_KEY));

        assert!(!return_home_refill(&mut game.public));
        assert!(!game.public.accumulations.contains_key(&Space::Fishing));
    }

    #[test]
    fn c051_zero_food_non_owner_cannot_use_fishing() {
        let mut game = game_with_c051_already_played(3, 0, 5104);
        game.public.active_player = 1;
        game.public.players[1].supply.set(Good::Food, 0);
        game.public.accumulations.insert(Space::Fishing, 3);

        assert!(!game.available_spaces().contains(&Space::Fishing));
        assert!(!game.legal_spaces().contains(&Space::Fishing));
        let snapshot = game.public.clone();
        let result = game.apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        });
        assert!(result.is_err());
        assert_eq!(game.public, snapshot);
    }

    #[test]
    fn c051_refill_places_two_food_once_per_round_on_returning_home() {
        let mut game = game_with_c051_already_played(3, 0, 5105);
        game.public.active_player = 1;
        game.public.players[1].supply.set(Good::Food, 3);
        game.public.accumulations.insert(Space::Fishing, 2);
        game.apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("non-owner pays the toll and takes Fishing");
        assert!(!game.public.accumulations.contains_key(&Space::Fishing));

        // Returning home places 2 food from the general supply on Fishing.
        game.run_pre_harvest_returning_home_stages()
            .expect("returning home phase runs after the C051 toll");
        assert_eq!(game.public.accumulations.get(&Space::Fishing).copied(), Some(2));
        assert!(!game.public.card_uses.contains_key(TOLL_PAID_KEY));

        // The round-scoped flag was consumed: a second refill is a no-op.
        assert!(!return_home_refill(&mut game.public));
        assert_eq!(game.public.accumulations.get(&Space::Fishing).copied(), Some(2));
    }

    #[test]
    fn c051_helper_refill_is_once_per_round_and_additive() {
        let mut public = game_with_c051_already_played(3, 0, 5106).public;
        public.accumulations.insert(Space::Fishing, 1);
        public.card_uses.insert(TOLL_PAID_KEY.to_owned(), 2);

        assert!(return_home_refill(&mut public));
        assert_eq!(public.accumulations.get(&Space::Fishing).copied(), Some(3));
        assert!(!return_home_refill(&mut public));
        assert_eq!(public.accumulations.get(&Space::Fishing).copied(), Some(3));
    }
}
