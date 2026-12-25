// D166 厩の乳搾り (Stable Milker) - per-card definition (Issue #3219).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (source of truth: data/bga-card-base-ledger.csv row D166
// `card_text`): 「同じ手番中に厩2以上を建設するたび、追加で牛1を得る。」
// The rule reading recorded in the spec's review.notes (BGA wiki ?p=2755 and
// Unofficial Compendium v4.1 agree, per docs/rule-decisions.md 2026-12-14
// D162-D166 batch): the count is the owner's own turn total, so 3-4 stables
// in one turn still pay exactly 1 cattle, one stable in each of two turns
// never combines, and worker-action builds plus card-effect builds (C094
// 厩掃除人's anytime Build Stables) count together.
//
// Identity (ledger row + data/bga-card-specs/D166.json): occupation, no
// play cost, no printed prerequisite, 0 printed points, `post_play =
// played_area`. Printed for 4 players only (ledger/spec eligible_2/3: no,
// eligible_4: yes; Consul Dirigens eligibility). The definition carries no
// MinimumPlayers guard, exactly as its band-D literal did: the deal pool
// takes player-count eligibility from the ledger columns, and the shared
// player-count projection must keep seeing the unguarded effect —
// tests/t_06b8f2e3_fence_stable_triggers.rs drives D166 through a raw
// 2-player set, where a trailing MinimumPlayers(4) run would strip the
// effect at projection time.
//
// Effect: rides the existing
// `CardEffect::AfterTurnMultipleStablesGainAnimal { min_stables: 2,
// animal: Cattle, amount: 1 }` vocabulary, so no new variant and no engine
// change was needed (Issue #3219 touches the card file only). The
// condition fires on the WorkerPlaced event whose build takes the turn's
// total across the threshold (`earlier < 2 && earlier + built >= 2`, with
// `free_action_stables_this_turn` folding the free C094 builds into the
// same turn), and C094's workerless builds settle through
// `dispatch_stable_build_rewards` with a synthetic WorkerPlaced trigger,
// so every combination pays exactly once per turn. The shared
// non-retroactive predicate `d166_triggers_on_two_stables_same_turn`
// lives in src/fence_and_stable_triggers.rs.
//
// Spec: data/bga-card-specs/D166.json (`effects: null`,
// `review.status = needs_resolution`: the recorded V01/V02 vocabulary-gap
// note predates the AfterTurnMultipleStablesGainAnimal wiring and, like
// D155, stays untouched here — the ledger/spec status sync belongs to the
// batch step that owns those files), contract:
// data/bga-card-tests/D166.json (four cases, mirrored by the tests below).
//
// Registration: build.rs collects this file into
// `all_per_card_definitions()`, which `verified_band_a_cards()` chains, so
// D166 reaches the default registry exactly once. The definition left
// src/cards/band_d.rs (Issue #3219): a second `id: "D166"` literal would
// be a duplicate definition site that
// scripts/audit_card_reachability.py --check rejects, and band D's
// trailing exact-id chain stays D056-only (Issue #3113). Existing
// behaviour coverage outside this file stays in place: `c094_d166_*` in
// src/cards/band_c_tests.rs and `d166_grants_one_cattle_*` in
// tests/t_06b8f2e3_fence_stable_triggers.rs.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Animal;

/// Returns the CardDefinition for D166 厩の乳搾り (Stable Milker).
///
/// Occupation, no cost, 0 printed points; whenever the owner's turn builds
/// 2 or more stables in total, gain 1 cattle (once per turn).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D166".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::AfterTurnMultipleStablesGainAnimal {
            min_stables: 2,
            animal: Animal::Cattle,
            amount: 1,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, default_registry, verified_band_a_cards,
        verified_band_d_cards, CardEffect, CardKind, PostPlayDestination,
    };
    use crate::engine::{Action, AnytimePayload, Detail, FreeAction};
    use crate::model::{Animal, Config, Game, Space};

    const CARD: &str = "D166";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D166.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D166.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d166_definition_matches_the_printed_card_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::AfterTurnMultipleStablesGainAnimal {
                min_stables: 2,
                animal: Animal::Cattle,
                amount: 1,
            }],
            "2 stables in one turn pay exactly 1 cattle"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D166 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "厩の乳搾り");
        assert_eq!(spec["identity"]["name_en"], "Stable Milker");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(
            spec["bga"]["eligibility"],
            serde_json::json!({"2": "no", "3": "no", "4": "yes"})
        );
        assert_eq!(spec["post_play"]["destination"], "played_area");

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("D166 contract");
        let contract: Vec<&str> = tests["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(contract, spec_ids, "spec ids must match the contract");
        assert_eq!(
            contract,
            vec![
                "D166-build-2-stables-same-turn",
                "D166-build-3-stables-same-turn-grants-one",
                "D166-build-1-stable-each-across-two-turns-no-trigger",
                "D166-build-2-stables-via-action-and-card-same-turn",
            ],
            "the four printed cases must stay"
        );
    }

    // ---------------- auto-registration / pool ----------------

    #[test]
    fn d166_is_collected_into_the_generated_per_card_registration() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains:
        // exactly one D166 reaches the default registry (the definition left
        // src/cards/band_d.rs in Issue #3219, so band D carries no second
        // site) and only the 4-player deal pool holds it.
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "build.rs must collect D166 exactly once"
        );
        assert_eq!(
            all_per_card_definitions()
                .into_iter()
                .find(|card| card.id == CARD)
                .expect("D166 in the per-card collector"),
            card_definition()
        );
        assert_eq!(
            verified_band_a_cards()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "the band-A chain must register D166 exactly once"
        );
        assert_eq!(
            verified_band_d_cards()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            0,
            "band D must not carry a second definition site"
        );
        let registry = default_registry();
        let entry = registry
            .get_by_external(CARD)
            .expect("D166 in default registry");
        use crate::card_pool::Eligibility;
        assert_eq!(entry.review.eligible_at_2, Eligibility::No);
        assert_eq!(entry.review.eligible_at_3, Eligibility::No);
        assert_eq!(entry.review.eligible_at_4, Eligibility::Yes);
        assert_eq!(
            entry.to_card_definition(),
            card_definition(),
            "the registry keeps the printed definition"
        );
        assert!(card_set_for_game(4, true).definition(CARD).is_some());
        assert!(card_set_for_game(2, true).definition(CARD).is_none());
        assert!(card_set_for_game(3, true).definition(CARD).is_none());
    }

    // ---------------- real-engine behaviour ----------------

    /// A four-player full-catalog game (D166 is printed for four) where seat
    /// 0 owns every id in `played`, is about to act, and can pay for any
    /// build here — the `four_player_game_with` fixture pattern from
    /// src/cards/band_c_tests.rs.
    fn game_with(played: &[&str]) -> Game {
        let set = card_set_for_game(4, true);
        for id in played {
            assert!(set.definition(id).is_some(), "{id} must be in the pool");
        }
        let config = Config {
            players: 4,
            seed: 94,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| !played.contains(&id.as_str()));
        }
        game.cards
            .undealt
            .retain(|id| !played.contains(&id.as_str()));
        let owner = &mut game.public.players[0];
        for id in played {
            owner.played_cards.push((*id).to_owned());
        }
        owner.supply.wood = 12;
        owner.supply.food = 8;
        game.public.start_player = 0;
        game.public.active_player = 0;
        game
    }

    fn farm_expansion(rooms: &[usize], stables: &[usize]) -> Action {
        Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: rooms.to_vec(),
                stables: stables.to_vec(),
            },
        }
    }

    /// C094 厩掃除人's anytime "Build Stables without person" free action.
    fn c094_build(count: u8, cells: &[usize]) -> FreeAction {
        FreeAction::CardAnytime {
            card_id: "C094".to_owned(),
            effect_index: 0,
            payload: AnytimePayload::BuildStables {
                count,
                cells: cells.to_vec(),
            },
        }
    }

    fn place(game: &mut Game, space: Space) {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("ordinary placement");
    }

    fn cattle(game: &Game) -> u32 {
        game.public.players[0].animal_count(Animal::Cattle)
    }

    /// Contract D166-build-2-stables-same-turn: one build action raising the
    /// turn's stable total to 2 pays exactly 1 cattle.
    #[test]
    fn d166_grants_one_cattle_for_two_stables_in_one_turn() {
        let mut game = game_with(&[CARD]);
        game.apply(farm_expansion(&[], &[1, 2])).expect("two stables");
        assert_eq!(cattle(&game), 1);
    }

    /// Contract D166-build-3-stables-same-turn-grants-one: 3 stables in one
    /// turn still pay only 1 cattle.
    #[test]
    fn d166_grants_exactly_one_cattle_for_three_stables_in_one_turn() {
        let mut game = game_with(&[CARD]);
        game.apply(farm_expansion(&[], &[1, 2, 3]))
            .expect("three stables");
        assert_eq!(cattle(&game), 1, "3 stables pay one cattle, not three");
    }

    /// Contract D166-build-1-stable-each-across-two-turns-no-trigger: one
    /// stable in each of two separate turns never crosses the threshold.
    #[test]
    fn d166_does_not_combine_one_stable_across_two_turns() {
        let mut game = game_with(&["C094", CARD]);
        game.apply_free(0, c094_build(1, &[1])).expect("first turn");
        assert_eq!(cattle(&game), 0, "a single stable pays nothing");
        for space in [
            Space::GrainSeeds,
            Space::DayLaborer,
            Space::ClayPit,
            Space::Forest,
        ] {
            place(&mut game, space);
        }
        assert_eq!(
            game.public.active_player, 0,
            "seat 0 reaches its next turn"
        );
        game.apply_free(0, c094_build(1, &[2])).expect("second turn");
        assert_eq!(
            cattle(&game),
            0,
            "one stable in each of two turns never combines"
        );
    }

    /// Contract D166-build-2-stables-via-action-and-card-same-turn: a C094
    /// free build plus a worker-action stable in the same turn totals 2 and
    /// pays 1 cattle.
    #[test]
    fn d166_combines_a_worker_action_and_a_card_build_in_one_turn() {
        let mut game = game_with(&["C094", CARD]);
        game.apply_free(0, c094_build(1, &[1])).expect("card build");
        assert_eq!(cattle(&game), 0, "one stable alone does not trigger");
        game.apply(farm_expansion(&[], &[2]))
            .expect("worker build in the same turn");
        assert_eq!(cattle(&game), 1, "the turn total reaches 2 stables");
    }
}
