// C089 厩の親方 (Stable Master) — per-card definition (Issue #3509).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row C089 `card_text`, the
// authoritative transcription):
//   When you play this card, you may immediately build exactly 1 stable for
//   1 wood. Exactly one of your unfenced stables can hold up to 3 animals of
//   one type.
//
// Identity (ledger row + data/bga-card-specs/C089.json): occupation, no cost,
// no prerequisites, 0 printed points, `post_play = played_area`, eligible at
// 2/3/4 players.
//
// Rule reading:
// - On play, the owner may build exactly 1 stable paying 1 wood. The build is
//   the owner's own choice, so the ordinary Web turn raises
//   `PendingKind::BuildStable` (`source_card = C089`, `wood_cost = 1`, the
//   legal sites) and the owner accepts one site or declines. The offer is
//   skipped when the owner cannot pay 1 wood or no legal site remains — the
//   play itself always succeeds. The one-shot path (`Game::apply`, used by the
//   CPU, the simulator and replay) resolves the same offer with the legal
//   default (accept the first offered site), which is what keeps
//   `simulator_test_status` valid; see `src/on_play_real_actions.rs`
//   (`paid_on_play_stable_offer`) and `src/card_events/resolve/on_play.rs`.
// - Passive: exactly one unfenced stable may hold up to 3 animals of one
//   type. Modelled by `PassiveRule::OneUnfencedStableCapacity3`, latched on
//   play into `Player::c089_stable_master` (the E012 pattern). The capacity
//   applies to exactly one unfenced stable: the first unfenced stable in
//   farm order that holds animals of a single type, up to 3 of that type;
//   every other unfenced stable keeps the normal (+E012) capacity. The
//   chosen stable is derived live from board state, so fencing it in (it
//   becomes a pasture cell) ends the enhancement for that cell and another
//   unfenced stable may then take the slot.
//
// Sources: the printed card text is the primary source. Cross-checks are
// secondary (BGA wiki card page ?p=3000 and the English list page, both
// recorded in data/bga-card-specs/C089.json; the Unofficial Agricola
// Compendium entry for C089 agrees verbatim). No official ruling resolving
// the E208/E029 interaction or the "chosen stable moves" question was found;
// see data/bga-card-specs/C089.json `review.notes`.
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`, which `verified_band_c_cards()` chains, so
// the definition reaches the default registry without a second `id:` literal.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, PassiveRule, PostPlayDestination,
    StablePlacementScope,
};

/// Returns the CardDefinition for C089 (Stable Master).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C089".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayBuildStable {
                amount: 1,
                wood_cost: 1,
                scope: StablePlacementScope::AnySite,
            },
            CardEffect::Passive {
                rule: PassiveRule::OneUnfencedStableCapacity3,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, CardEffect, CardKind, CardSet,
        PassiveRule, PostPlayDestination, StablePlacementScope,
    };
    use crate::engine::{Action, AnimalPlan, Detail};
    use crate::model::{Animal, Config, Game, Good, Player, RoundCard, Space, Tile};

    const CARD: &str = "C089";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C089.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C089.json"
    ));

    #[test]
    fn c089_definition_matches_the_ledger_row() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert!(matches!(
            &definition.effects[..],
            [
                CardEffect::OnPlayBuildStable {
                    amount: 1,
                    wood_cost: 1,
                    scope: StablePlacementScope::AnySite,
                },
                CardEffect::Passive {
                    rule: PassiveRule::OneUnfencedStableCapacity3,
                },
            ]
        ));
    }

    #[test]
    fn c089_spec_and_contract_describe_the_same_reading() {
        assert!(SPEC.contains("\"card_id\""));
        assert!(SPEC.contains("\"kind\""));
        assert!(SPEC.contains("\"printed_points\""));
        assert!(SPEC.contains("\"destination\""));
        assert!(SPEC.contains("\"build_stable\""));
        assert!(SPEC.contains("\"modify_capacity\""));
        assert!(SPEC.contains("single_unfenced_stable"));
        assert!(TESTS.contains("\"C089-on-play-stable\""));
        assert!(TESTS.contains("\"wood_delta\""));
        assert!(TESTS.contains("\"stables_delta\""));
        assert!(TESTS.contains("\"C089-capacity-bonus\""));
        assert!(TESTS.contains("\"C089-single-type-limit\""));
    }

    #[test]
    fn c089_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
    }

    #[test]
    fn c089_is_collected_into_the_game_card_set_at_every_count() {
        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("C089 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::Occupation);
            assert_eq!(card.cost, Vec::<(Good, u32)>::new());
            assert_eq!(card.points, 0);
            assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        }
    }

    #[test]
    fn c089_needs_no_cost_and_no_round_gate() {
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let card = set.definition(CARD).expect("C089 in set");
        assert!(can_play(&set, card, &Player::new(0, 0), 1, 0), "round 1");
        assert!(can_play(&set, card, &Player::new(0, 0), 14, 0), "round 14");
    }

    #[test]
    fn c089_joins_the_default_registry() {
        assert!(crate::registry::build_default_registry()
            .expect("default registry builds")
            .get_by_external(CARD)
            .is_some());
    }

    /// A 2-player game with C089 in seat 0's hand. Non-occupation cards of
    /// seat 0 are parked in the undealt pool so they cannot interfere.
    fn game_with_c089_in_hand(seed: u64) -> Game {
        let set = card_set_for_game(2, true);
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed,
                additional_action_space_enabled: true,
            },
            set,
        )
        .expect("C089 scenario game setup");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != "C089");
        }
        game.cards.undealt.retain(|id| id != "C089");
        for id in std::mem::take(&mut game.cards.hands[0]) {
            let kind = game.card_set.definition(&id).unwrap().kind;
            if kind == CardKind::Occupation {
                game.cards.hands[0].push(id);
            } else {
                game.cards.undealt.push(id);
            }
        }
        game.cards.hands[0].push("C089".to_string());
        game
    }

    fn seat0_action(game: &mut Game, space: Space, detail: Detail) {
        game.public.active_player = 0;
        game.apply(Action { space, detail })
            .expect("scenario action should resolve");
    }

    /// Reopen an accumulation space for the next fixture acquisition by
    /// rolling back only that space's one-shot occupancy and the matching
    /// worker count, then re-validating the ledger before the next action.
    /// (The fencing scenario in tests/farm_animals.rs uses the same reset.)
    fn reopen_space(game: &mut Game, space: Space) {
        game.public.used.remove(&space);
        game.public.space_occupants.remove(&space);
        game.public.space_occupant_owner.remove(&space);
        if game.public.workers_placed[0] > 0 {
            game.public.workers_placed[0] -= 1;
        }
        game.validate().expect("fixture reopen keeps the ledger consistent");
    }

    fn play_c089(game: &mut Game) {
        seat0_action(
            game,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "C089".to_string(),
            },
        );
    }

    /// Acquire one animal of `animal` through the AnimalMarket, placing it
    /// in stable cell `cell`.
    fn acquire_into_stable(game: &mut Game, animal: Animal, cell: usize) {
        seat0_action(
            game,
            Space::AnimalMarket,
            Detail::Animals(AnimalPlan {
                animal,
                to_pastures: vec![],
                to_stables: vec![cell],
                pet: false,
                cook: 0,
                discard: 0,
                to_cards: vec![],
            }),
        );
    }

    fn try_acquire_into_stable(game: &mut Game, animal: Animal, cell: usize) -> Result<(), String> {
        game.public.active_player = 0;
        game.apply(Action {
            space: Space::AnimalMarket,
            detail: Detail::Animals(AnimalPlan {
                animal,
                to_pastures: vec![],
                to_stables: vec![cell],
                pet: false,
                cook: 0,
                discard: 0,
                to_cards: vec![],
            }),
        })
    }

    fn unfenced_stables(game: &Game, seat: usize) -> Vec<usize> {
        game.public.players[seat]
            .farm
            .iter()
            .enumerate()
            .filter(|(_, c)| c.stable && matches!(c.tile, Tile::Empty))
            .map(|(i, _)| i)
            .collect()
    }

    fn prepare_game(seed: u64) -> Game {
        let mut game = game_with_c089_in_hand(seed);
        game.public.players[0].supply.wood = 0;
        game.public.players[0].supply.food = 9;
        game.public.players[0].family = 5;
        game.public.work_quota[0] = 5;
        game
    }

    fn empty_farmyard_cells(game: &Game) -> Vec<usize> {
        game.public.players[0]
            .farm
            .iter()
            .enumerate()
            .filter(|(_, c)| matches!(c.tile, Tile::Empty) && !c.stable)
            .map(|(i, _)| i)
            .collect()
    }

    #[test]
    fn c089_on_play_builds_one_stable_for_one_wood_through_lessons() {
        let mut game = game_with_c089_in_hand(89);
        game.public.players[0].supply.wood = 3;
        game.public.players[0].supply.food = 5;
        let stables_before = unfenced_stables(&game, 0).len();
        play_c089(&mut game);
        assert_eq!(game.public.players[0].supply.wood, 2, "1 wood paid for the stable");
        assert_eq!(unfenced_stables(&game, 0).len(), stables_before + 1);
        assert!(game.public.players[0].played_cards.iter().any(|id| id == "C089"));
        assert!(game.public.players[0].c089_stable_master, "passive latched");
        assert!(game.pending.is_none(), "no decision is raised");
        game.validate().expect("state remains valid");
    }

    #[test]
    fn c089_on_play_without_wood_skips_the_build_but_the_play_succeeds() {
        let mut game = game_with_c089_in_hand(90);
        game.public.players[0].supply.wood = 0;
        game.public.players[0].supply.food = 5;
        let stables_before = unfenced_stables(&game, 0).len();
        play_c089(&mut game);
        assert_eq!(game.public.players[0].supply.wood, 0);
        assert_eq!(unfenced_stables(&game, 0).len(), stables_before);
        assert!(game.public.players[0].played_cards.iter().any(|id| id == "C089"));
        assert!(game.public.players[0].c089_stable_master, "passive latched even without the build");
        game.validate().expect("state remains valid");
    }

    #[test]
    fn c089_lone_unfenced_stable_holds_three_of_one_type_only() {
        let mut game = prepare_game(91);
        let cell = empty_farmyard_cells(&game)[0];
        game.public.players[0].farm[cell].stable = true;
        play_c089(&mut game);
        acquire_into_stable(&mut game, Animal::Sheep, cell);
        reopen_space(&mut game, Space::AnimalMarket);
        acquire_into_stable(&mut game, Animal::Sheep, cell);
        reopen_space(&mut game, Space::AnimalMarket);
        acquire_into_stable(&mut game, Animal::Sheep, cell);
        let stable = &game.public.players[0].farm[cell];
        assert_eq!(stable.stable_animal, Some(Animal::Sheep));
        assert_eq!(1 + stable.stable_extra, 3, "holds 3 of one type");
        // Over-capacity and mixed-species plans are rejected by the same
        // transactional apply path (a failed apply leaves state untouched).
        reopen_space(&mut game, Space::AnimalMarket);
        assert!(try_acquire_into_stable(&mut game, Animal::Sheep, cell).is_err(), "fourth sheep exceeds capacity 3");
        assert!(try_acquire_into_stable(&mut game, Animal::Boar, cell).is_err(), "mixed species in one stable");
        game.validate().expect("state remains valid");
    }

    #[test]
    fn c089_only_the_first_unfenced_stable_gets_capacity_three() {
        let mut game = prepare_game(92);
        play_c089(&mut game);
        let cells = empty_farmyard_cells(&game);
        let (first, second) = (cells[0], cells[1]);
        game.public.players[0].farm[first].stable = true;
        game.public.players[0].farm[second].stable = true;
        // First stable: 3 sheep through the market grants capacity 3.
        acquire_into_stable(&mut game, Animal::Sheep, first);
        reopen_space(&mut game, Space::AnimalMarket);
        acquire_into_stable(&mut game, Animal::Sheep, first);
        reopen_space(&mut game, Space::AnimalMarket);
        acquire_into_stable(&mut game, Animal::Sheep, first);
        // Second stable: one boar fits, a second boar does not.
        reopen_space(&mut game, Space::AnimalMarket);
        acquire_into_stable(&mut game, Animal::Boar, second);
        reopen_space(&mut game, Space::AnimalMarket);
        assert!(try_acquire_into_stable(&mut game, Animal::Boar, second).is_err(), "second stable keeps capacity 1");
        let p = &game.public.players[0];
        assert_eq!(1 + p.farm[first].stable_extra, 3);
        assert_eq!(p.farm[second].stable_animal, Some(Animal::Boar));
        assert_eq!(p.farm[second].stable_extra, 0);
        game.validate().expect("state remains valid");
    }

    #[test]
    fn c089_capacity_three_does_not_apply_before_the_card_is_played() {
        // Before C089 is played (not latched), every unfenced stable keeps
        // the normal capacity of 1: a second animal in the same stable is
        // rejected through the normal AnimalMarket path.
        let mut game = prepare_game(93);
        let cell = empty_farmyard_cells(&game)[0];
        game.public.players[0].farm[cell].stable = true;
        // game_with_c089_in_hand leaves C089 unplayed in hand.
        assert!(!game.public.players[0].c089_stable_master);
        acquire_into_stable(&mut game, Animal::Sheep, cell);
        reopen_space(&mut game, Space::AnimalMarket);
        assert!(
            try_acquire_into_stable(&mut game, Animal::Sheep, cell).is_err(),
            "capacity 3 must not apply before C089 is played"
        );
        let stable = &game.public.players[0].farm[cell];
        assert_eq!(stable.stable_animal, Some(Animal::Sheep));
        assert_eq!(stable.stable_extra, 0, "still holds exactly one");
        game.validate().expect("state remains valid");
    }

    #[test]
    fn c089_fencing_the_enhanced_stable_moves_capacity_three_to_another_stable() {
        // Fence the enhanced stable into a pasture through the normal
        // Fencing space: the enhancement ends for that cell (its animals
        // move into the pasture) and capacity 3 shifts to the next
        // unfenced stable.
        let mut game = prepare_game(94);
        play_c089(&mut game);
        // play_c089 auto-builds one stable (wood is 0 in prepare_game, so
        // the build is skipped; assert that to keep the fixture minimal).
        assert_eq!(unfenced_stables(&game, 0).len(), 0, "no auto-built stable interferes");
        let cells = empty_farmyard_cells(&game);
        // Cell 0 borders the house rooms, so a one-cell pasture there is
        // rejected ("pasture may not touch house"); pick the first
        // empty-farmyard pair whose cells do not touch the house.
        let touches_house = |game: &Game, cell: usize| {
            crate::model::neighbors(cell).iter().any(|&n| {
                matches!(game.public.players[0].farm[n].tile, Tile::Room)
                    || matches!(game.public.players[0].farm[cell].tile, Tile::Room)
            })
        };
        let pair = (0..cells.len() - 1)
            .map(|i| (cells[i], cells[i + 1]))
            .find(|&(a, b)| !touches_house(&game, a) && !touches_house(&game, b))
            .expect("a non-house-touching empty-farmyard pair exists");
        let (first, second) = pair;
        game.public.players[0].farm[first].stable = true;
        game.public.players[0].farm[second].stable = true;
        // Put three sheep in the enhanced (first) stable through the normal
        // AnimalMarket path. Fencing must move all of them into the new
        // pasture and clear the extra head count.
        acquire_into_stable(&mut game, Animal::Sheep, first);
        reopen_space(&mut game, Space::AnimalMarket);
        acquire_into_stable(&mut game, Animal::Sheep, first);
        reopen_space(&mut game, Space::AnimalMarket);
        acquire_into_stable(&mut game, Animal::Sheep, first);
        assert_eq!(1 + game.public.players[0].farm[first].stable_extra, 3);
        assert_eq!(game.public.players[0].c089_chosen_stable_cell(), Some(first));
        // Reveal the Fencing round card and fence the first stable through
        // the normal Fencing space (same fixture as tests/farm_animals.rs).
        if !game.public.revealed.contains(&RoundCard::Fencing) {
            let at = game
                .hidden_round_deck
                .iter()
                .position(|&x| x == RoundCard::Fencing)
                .unwrap();
            let old = game.public.revealed[0];
            game.public.revealed[0] = RoundCard::Fencing;
            game.hidden_round_deck[at] = old;
        }
        game.public.players[0].supply.wood = 15;
        seat0_action(
            &mut game,
            Space::Fencing,
            Detail::Fence {
                pastures: vec![vec![first]],
            },
        );
        let p = &game.public.players[0];
        // The enhanced stable became a pasture cell: its sheep moved to
        // the pasture, the cell no longer carries direct stable animals,
        // and the enhancement no longer targets it.
        assert!(
            p.pastures.iter().any(|past| past.quantity == 3),
            "all three sheep move into the new pasture"
        );
        assert_eq!(p.animal_count(Animal::Sheep), 3, "fencing conserves every sheep");
        assert_eq!(p.farm[first].stable_animal, None);
        assert_eq!(p.farm[first].stable_extra, 0);
        assert_eq!(
            p.c089_chosen_stable_cell(),
            Some(second),
            "capacity 3 shifts to the remaining unfenced stable"
        );
        assert_eq!(p.unfenced_stable_cell_capacity(first), 1);
        assert_eq!(p.unfenced_stable_cell_capacity(second), 3);
        game.validate().expect("state remains valid after fencing");
        // The shifted enhancement is live through the normal path: the
        // second stable now holds 3 boars, and a fourth is rejected.
        reopen_space(&mut game, Space::AnimalMarket);
        acquire_into_stable(&mut game, Animal::Boar, second);
        reopen_space(&mut game, Space::AnimalMarket);
        acquire_into_stable(&mut game, Animal::Boar, second);
        reopen_space(&mut game, Space::AnimalMarket);
        acquire_into_stable(&mut game, Animal::Boar, second);
        reopen_space(&mut game, Space::AnimalMarket);
        assert!(try_acquire_into_stable(&mut game, Animal::Boar, second).is_err(), "fourth boar exceeds shifted capacity 3");
        assert_eq!(1 + game.public.players[0].farm[second].stable_extra, 3);
        game.validate().expect("state remains valid");
    }

    #[test]
    fn c089_validate_rejects_a_fourth_animal_in_the_enhanced_stable() {
        // validate() must count total head (1 + stable_extra) against the
        // per-cell capacity: an enhanced stable (capacity 3) holding a
        // fourth animal (stable_extra 3) is over capacity even though
        // stable_extra alone (3) does not exceed the capacity.
        let mut game = prepare_game(95);
        play_c089(&mut game);
        let cell = empty_farmyard_cells(&game)[0];
        game.public.players[0].farm[cell].stable = true;
        acquire_into_stable(&mut game, Animal::Sheep, cell);
        reopen_space(&mut game, Space::AnimalMarket);
        acquire_into_stable(&mut game, Animal::Sheep, cell);
        reopen_space(&mut game, Space::AnimalMarket);
        acquire_into_stable(&mut game, Animal::Sheep, cell);
        game.validate().expect("three animals in the enhanced stable is valid");
        // Forge the over-capacity state directly (the apply path would
        // reject the fourth animal, so the illegal state can only be
        // constructed by hand) and require validate() to reject it.
        game.public.players[0].farm[cell].stable_extra = 3;
        assert!(
            game.validate().is_err(),
            "validate must reject 1 + stable_extra = 4 > capacity 3"
        );
    }
}
