// E093 牽引役 (Motivator) - per-card definition (Issue #3445).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Occupation, no cost, 0 printed points, no prerequisite, stays in the played
// area (ledger row E093 and data/bga-card-specs/E093.json).
//
// Printed meaning (ledger row E093 `card_text`, the authoritative source the
// Issue names; paraphrased here, not transcribed): on the owner's first work
// turn of every round, when no farmyard space is unused, the owner may place
// one person from the general supply.
//
// The effect is engine-level, so this definition carries `effects: vec![]` on
// purpose (the same shape as B024/D024/E092; `scripts/card_impl_diff.py`
// keeps E093 in ENGINE_WIRED_EFFECTS for exactly this shape):
//   * `Game::grant_e093_extra_person` (src/engine/work.rs) runs for every seat
//     from `Game::start_round`. When the printed condition holds it adds one
//     extra placement to that round's quota and records a
//     `TemporaryWorkerReturnPolicy::ReturnToSupply` entry in
//     `PublicState::temporary_workers`.
//   * the round boundary rebuilds `work_quota` from `Player::family` and
//     clears the temporary ledger, which is the printed return of the person
//     to the supply (`docs/rule-decisions.md` 2026-12-24): the family never
//     grows, the person costs no food, and the next round may grant again.
//   * `validate_player_state_with_granted_persons` lets the quota exceed the
//     family by exactly the granted persons; every other bound stays exact.
//
// Timing note: the condition is evaluated when the round opens. That is the
// start player's first turn exactly, and for the other seats it is still
// before their first turn of the round (a seat cannot write to its own
// farmyard before that turn, and the harvest that decides unused spaces
// already settled at the round boundary). The card therefore acts from the
// round that opens while it is already in the played area; a card played
// later in a round first acts in the next round.
//
// Spec: data/bga-card-specs/E093.json; contract: data/bga-card-tests/E093.json.

use crate::cards::{CardDefinition, CardKind, PostPlayDestination};

/// Returns the CardDefinition for E093 牽引役 (Motivator).
///
/// Occupation, no cost, no prerequisite, 0 printed points, played area. The
/// printed grant is applied at the round boundary in the engine (see the file
/// header), so the effect vector stays empty by design.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E093".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_basic_card_set, CardKind,
        PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Player, Space, Tile};

    const CARD: &str = "E093";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E093.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E093.json"
    ));

    fn work(game: &mut Game, space: Space) {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("worker placement applies");
    }

    /// Use every unused farmyard space without touching the room cells, the
    /// stable budget, the fence budget or the field-connectivity rule: an
    /// empty field tile is a used space (「未使用の農場スペース」).
    fn fill_farmyard(player: &mut Player) {
        for cell in player.farm.iter_mut() {
            if matches!(cell.tile, Tile::Empty) {
                cell.tile = Tile::Field {
                    crop: None,
                    remaining: 0,
                };
            }
        }
    }

    /// Two-player game whose opening round has already run its round-start
    /// trigger. `Game::with_cards` opens round 1 itself, so moving the card
    /// into the played area and opening the next round is what puts E093 in
    /// play *before* a round opens (the printed timing). Each seat gets
    /// `family` members and, when `full_farmyard` is set, a completely used
    /// farmyard.
    fn e093_game(seed: u64, family: u8, full_farmyard: bool, with_card: bool) -> Game {
        let mut set = verified_basic_card_set(2).expect("verified 2-player set");
        set.definitions.push(card_definition());
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("E093 scenario setup");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        for player in &mut game.public.players {
            player.family = family;
            if family > 2 {
                // The larger family counts only exercise the printed
                // condition; give them the rooms a real farm would have.
                let extra_rooms = usize::from(family) - 2;
                for cell in player.farm.iter_mut().skip(1).take(extra_rooms) {
                    cell.tile = Tile::Room;
                }
            }
            if full_farmyard {
                fill_farmyard(player);
            }
        }
        if with_card {
            game.public.players[0].played_cards.push(CARD.to_owned());
        }
        game.public.start_player = 0;
        game.start_round().expect("round 1 starts");
        game
    }

    fn granted_persons(game: &Game, seat: usize) -> usize {
        crate::worker_placement_ops::seat_temporary_workers_remaining(&game.public, seat)
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn e093_definition_matches_the_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert!(
            definition.effects.is_empty(),
            "the grant is engine-level, like B024/D024/E092"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E093 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "牽引役");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));

        let contract: serde_json::Value = serde_json::from_str(CONTRACT).expect("E093 contract");
        let case_ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec case ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(case_ids, spec_ids, "the spec and the contract list the same cases");
    }

    #[test]
    fn e093_is_collected_once_and_dealt_from_the_default_pool() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "build.rs must collect the per-card file exactly once"
        );
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("E093 joins the collected per-card pool");
            assert_eq!(card.kind, CardKind::Occupation);
            assert_eq!(card.cost, vec![]);
            assert_eq!(card.points, 0);
        }
    }

    // ---------------- the printed grant ----------------

    /// Contract E093-normal: a full farmyard with a person still in the supply
    /// adds exactly one placement to that round, and the person is not fed.
    #[test]
    fn e093_grants_one_extra_person_when_the_farmyard_is_full() {
        let game = e093_game(3445, 2, true, true);
        assert_eq!(
            game.public.work_quota,
            vec![3, 2],
            "seat 0 places three persons, seat 1 keeps its two"
        );
        assert_eq!(granted_persons(&game, 0), 1);
        assert_eq!(granted_persons(&game, 1), 0);
        assert_eq!(
            game.public.temporary_workers.get(&0).map(|grants| grants[0].0.as_str()),
            Some(CARD),
            "the grant is recorded so the round boundary can return it"
        );
        assert_eq!(
            game.public.work_quota[0] - game.public.workers_placed[0],
            3,
            "seat 0 can still place three persons in round 1"
        );
        assert_eq!(
            game.public.players[0].family, 2,
            "the person from the supply never joins the family"
        );
        assert_eq!(
            crate::worker_placement_ops::seat_family_count_for_feeding(&game.public, 0),
            2,
            "the person costs no food"
        );
        game.validate()
            .expect("a granted person is a structurally valid state");
    }

    /// Contract E093-spaces-available: an unused farmyard space keeps the card
    /// dormant.
    #[test]
    fn e093_does_nothing_with_an_unused_farmyard_space() {
        let game = e093_game(3446, 2, false, true);
        assert_eq!(game.public.work_quota, vec![2, 2]);
        assert_eq!(granted_persons(&game, 0), 0);
        assert!(game.public.temporary_workers.is_empty());
    }

    /// The printed condition needs a person that is still in the general
    /// supply: with all five tokens in the family there is nothing to place.
    #[test]
    fn e093_needs_a_person_left_in_the_supply() {
        let game = e093_game(3447, 5, true, true);
        assert_eq!(game.public.work_quota, vec![5, 5]);
        assert_eq!(granted_persons(&game, 0), 0);
        assert!(game.public.temporary_workers.is_empty());
    }

    /// Without the card the full farmyard grants nothing.
    #[test]
    fn e093_does_nothing_without_the_card() {
        let game = e093_game(3448, 2, true, false);
        assert_eq!(game.public.work_quota, vec![2, 2]);
        assert_eq!(granted_persons(&game, 0), 0);
        assert!(game.public.temporary_workers.is_empty());
    }

    // ---------------- round lifecycle ----------------

    /// Contract E093-multiple-rounds: the granted person acts in the round it
    /// was granted for (a third placement for seat 0), the round ends only
    /// after it is placed, and the returning-home boundary puts the person
    /// back into the supply so the next round can grant again.
    #[test]
    fn e093_extra_person_acts_then_returns_to_the_supply() {
        let mut game = e093_game(3449, 2, true, true);
        let opening_round = game.public.round;
        assert_eq!(game.public.work_quota, vec![3, 2]);

        work(&mut game, Space::Forest);
        assert_eq!(game.public.workers_placed, vec![1, 0]);
        assert_eq!(game.public.active_player, 1);
        work(&mut game, Space::ClayPit);
        work(&mut game, Space::ReedBank);
        work(&mut game, Space::Fishing);
        assert_eq!(
            game.public.workers_placed,
            vec![2, 2],
            "seat 0 still has the granted person to place"
        );
        assert_eq!(
            game.public.active_player, 0,
            "the round ends only after the granted placement"
        );

        work(&mut game, Space::DayLaborer);
        assert_eq!(
            game.public.round,
            opening_round + 1,
            "the granted placement closes the round"
        );
        for player in &game.public.players {
            assert_eq!(player.family, 2, "the family never grows");
        }
        assert_eq!(
            game.public.work_quota,
            vec![3, 2],
            "the next round grants the person again while the farmyard stays full"
        );
        assert_eq!(game.public.workers_placed, vec![0, 0]);
        assert_eq!(granted_persons(&game, 0), 1);
        game.validate()
            .expect("the round after the return is a valid state");
    }

    #[test]
    fn e093_granted_person_survives_save_and_reload() {
        let game = e093_game(3450, 2, true, true);
        let before = game.state_hash();
        let saved = game.save_json().expect("save");
        // The scenario moves the card into play by hand, so `Game::load_json`
        // is not the right reader here: it replays `log.events` and rejects a
        // snapshot the log does not reproduce ("saved game differs from logged
        // action replay"). The state round-trip is what this test pins, and
        // the quota/temporary ledger must survive it unchanged.
        let restored: Game = serde_json::from_str(&saved).expect("deserialize");
        assert_eq!(restored.state_hash(), before);
        assert_eq!(restored.integrity_hash(), game.integrity_hash());
        assert_eq!(restored.public.work_quota, vec![3, 2]);
        assert_eq!(granted_persons(&restored, 0), 1);
    }
}
