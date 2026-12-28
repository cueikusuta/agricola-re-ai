// E125 遅れてきた旅人 (Delayed Wayfarer) - per-card definition (Issue #3596).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Occupation, no cost, 0 printed points, no prerequisite, stays in the played
// area (ledger row E125 and data/bga-card-specs/E125.json).
//
// Printed meaning (ledger row E125 `card_text`, the authoritative source the
// Issue names; paraphrased here, not transcribed): when played, immediately
// gain 1 building resource of your choice (wood, clay, reed or stone);
// additionally, in the round the card is played only, after every person has
// been placed, you may place 1 person from your personal supply.
//
// The two halves use the two existing mechanisms, with no new `CardEffect`
// variant:
//   * the resource is `CardEffect::OnPlayChoiceGain` over the four building
//     resources. Occupation plays carry the choice as action data
//     (`Detail::PlayOccupationChoice`), exactly like B113/B141: the plain
//     occupation detail is refused for E125 because the printed gain is not
//     optional. `play_occupation_with_fee_impl` (src/engine/work.rs)
//     validates the option index, applies the gain after the play dispatch
//     via `crate::cards::apply_choice_gain`, and then runs the grant below.
//   * the extra person is engine-level, like E093:
//     `Game::grant_e125_extra_person` (src/engine/work.rs) adds one placement
//     to the owner's `work_quota` for the played round and records a
//     `TemporaryWorkerReturnPolicy::ReturnToSupply` entry in
//     `PublicState::temporary_workers`. The round boundary rebuilds the quota
//     from `Player::family` and clears the ledger, which is exactly the
//     printed "this round only": next round the same card grants nothing.
//     With all five persons already in the family nothing is left in the
//     supply, so the grant is skipped (family < MAX_FAMILY_MEMBERS).
//
// Timing note (documented approximation): the printed person placed is the
// one played *after all placements*, at the end of the work phase. The
// engine's quota model has no such post-phase trigger, so the granted quota
// is usable from the owner's next turn of the played round — which is still
// before the returning-home phase and never survives into the next round.
// `docs/rule-decisions.md` (2026-12-25) records this alongside the stricter
// pending-trigger reading, which remains future vocabulary work.
//
// Spec: data/bga-card-specs/E125.json; contract: data/bga-card-tests/E125.json.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, ChoiceGainOption, PostPlayDestination,
};
use crate::model::Good;

/// Returns the CardDefinition for E125 遅れてきた旅人 (Delayed Wayfarer).
///
/// Occupation, no cost, no prerequisite, 0 printed points, played area. The
/// on-play resource choice is the `OnPlayChoiceGain` below; the round-only
/// extra person is granted by the engine on play (see the file header).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E125".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OnPlayChoiceGain {
            options: [Good::Wood, Good::Clay, Good::Reed, Good::Stone]
                .iter()
                .map(|&good| ChoiceGainOption {
                    good,
                    amount: 1,
                    per_animal: None,
                })
                .collect(),
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_basic_card_set, CardEffect,
        CardKind, ChoiceGainOption, PostPlayDestination,
    };
    use crate::model::{Config, Game, Good, Tile};
    use crate::worker_placement_ops::{
        seat_temporary_workers_remaining, TemporaryWorkerReturnPolicy,
    };

    const CARD: &str = "E125";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E125.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E125.json"
    ));

    fn granted_persons(game: &Game, seat: usize) -> usize {
        seat_temporary_workers_remaining(&game.public, seat)
    }

    /// Two-player game with E125 already in seat 0's played area (when
    /// `with_card`) and the given family size. The played-area move is done
    /// by hand so the engine grant can be exercised directly.
    fn e125_game(seed: u64, family: u8, with_card: bool) -> Game {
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
        .expect("E125 scenario setup");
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
        }
        if with_card {
            game.public.players[0].played_cards.push(CARD.to_owned());
        }
        game
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn e125_definition_matches_the_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::OnPlayChoiceGain {
                options: [Good::Wood, Good::Clay, Good::Reed, Good::Stone]
                    .iter()
                    .map(|&good| ChoiceGainOption {
                        good,
                        amount: 1,
                        per_animal: None,
                    })
                    .collect(),
            }],
            "on play gain 1 building resource of choice (wood/clay/reed/stone)"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E125 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "遅れてきた旅人");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));

        let contract: serde_json::Value = serde_json::from_str(CONTRACT).expect("E125 contract");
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
    fn e125_is_collected_once_and_dealt_from_the_default_pool() {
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
                .expect("E125 joins the collected per-card pool");
            assert_eq!(card.kind, CardKind::Occupation);
            assert_eq!(card.cost, vec![]);
            assert_eq!(card.points, 0);
        }
    }

    // ---------------- the printed grant ----------------

    /// Contract E125-extra-person: in the played round the owner gains
    /// exactly one extra placement, recorded in the temporary ledger so the
    /// returning-home boundary can put the person back into the supply.
    #[test]
    fn e125_grants_one_extra_person_in_the_played_round() {
        let mut game = e125_game(3596, 2, true);
        let quota_before = game.public.work_quota[0];
        game.grant_e125_extra_person(0);
        assert_eq!(game.public.work_quota[0], quota_before + 1);
        assert_eq!(game.public.work_quota[1], 2, "the other seat is untouched");
        assert_eq!(granted_persons(&game, 0), 1);
        assert_eq!(granted_persons(&game, 1), 0);
        assert_eq!(
            game.public.temporary_workers.get(&0).map(|grants| grants[0].clone()),
            Some((CARD.to_owned(), TemporaryWorkerReturnPolicy::ReturnToSupply)),
            "the grant is recorded so the round boundary can return it"
        );
        assert_eq!(
            game.public.players[0].family, 2,
            "the person from the supply never joins the family"
        );
        game.validate()
            .expect("a granted person is a structurally valid state");
    }

    /// The grant is idempotent within the round: a second evaluation must
    /// not add another person (one played card, one extra placement).
    #[test]
    fn e125_grant_does_not_stack_within_the_round() {
        let mut game = e125_game(3597, 2, true);
        let quota_before = game.public.work_quota[0];
        game.grant_e125_extra_person(0);
        game.grant_e125_extra_person(0);
        assert_eq!(game.public.work_quota[0], quota_before + 1);
        assert_eq!(granted_persons(&game, 0), 1);
    }

    /// Contract E125-no-person-in-supply: with all five persons in the family
    /// nothing is left in the personal supply to place.
    #[test]
    fn e125_needs_a_person_left_in_the_supply() {
        let mut game = e125_game(3598, 5, true);
        game.public.work_quota = vec![5, 5];
        game.grant_e125_extra_person(0);
        assert_eq!(game.public.work_quota, vec![5, 5]);
        assert_eq!(granted_persons(&game, 0), 0);
        assert!(game.public.temporary_workers.is_empty());
    }

    /// Without the card in the played area the grant never fires.
    #[test]
    fn e125_does_nothing_without_the_card() {
        let mut game = e125_game(3599, 2, false);
        let quota_before = game.public.work_quota.clone();
        game.grant_e125_extra_person(0);
        assert_eq!(game.public.work_quota, quota_before);
        assert_eq!(granted_persons(&game, 0), 0);
        assert!(game.public.temporary_workers.is_empty());
    }

    /// Contract E125-not-next-round: the round boundary rebuilds the quota
    /// from the family and clears the temporary ledger, and the grant is
    /// bound to the play action, so no round after the played one offers the
    /// extra person again.
    #[test]
    fn e125_extra_person_does_not_survive_into_the_next_round() {
        let mut game = e125_game(3600, 2, true);
        game.grant_e125_extra_person(0);
        assert_eq!(granted_persons(&game, 0), 1);
        game.public.start_player = 0;
        game.start_round().expect("next round starts");
        assert_eq!(
            game.public.work_quota,
            vec![2, 2],
            "the next round keeps the plain family quota"
        );
        assert_eq!(granted_persons(&game, 0), 0);
        assert!(game.public.temporary_workers.is_empty());
        assert_eq!(
            game.public.players[0].family, 2,
            "the family never grows from the temporary person"
        );
        game.validate()
            .expect("the round after the return is a valid state");
    }
}
