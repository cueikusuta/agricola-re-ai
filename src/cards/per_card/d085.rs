// D085 読書家 (Reader) - per-card definition (Issue #3531).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row D085 `card_text`, the
// authoritative transcription the Issue names):
//   自分の前に（このカードを含んで）6枚の職業が並び次第、このカードに人物1人を収容できる。ドラフトバリアントを使用しているなら、職業7が必要。
// ("As soon as 6 occupations (including this card) are lined up in front of
// you, this card can house 1 person. If a draft variant is used, 7
// occupations are required.")
//
// Identity (ledger row + data/bga-card-specs/D085.json): occupation, no
// cost, no printed prerequisite, 0 printed points, `post_play =
// played_area`. Eligibility 2/3/4 players all `yes`.
//
// Vocabulary: the effect is a live-state person-capacity slot, not a room
// tile and not an on-play grant, so no registered `CardEffect` /
// `PassiveRule` expresses it (an unconditional housing passive would open
// the slot the moment D085 itself is played). As the Issue directs
// (「語彙が無ければカード専用実装で進める」), the definition therefore
// carries no effects (the E092 shape) and the slot is read live from the
// played area by the game-level capacity helpers
// (`Game::d085_residence_slots` / `Game::can_grow_family_with_room` in
// src/engine/card_hooks.rs), which delegate the threshold reading to
// `housing_family_exceptions_ops::d085_reader_residence_slots_for_player`
// (the PR #1530 helper module that already encodes D085). The slot counts
// only toward person capacity for room-requiring family growth;
// `Player::rooms()` is untouched, so room scoring, renovation cost and
// room-count conditions never see it (spec case
// `D085-does-not-count-as-house-room`).
//
// Rule readings (docs/rule-decisions.md 2026-12-14 Lane-C Batch C2-3, D085
// entry; spec `review.notes`):
// - Threshold: 6 played occupations including D085 itself in a non-draft
//   random-hand game; 7 in a draft-variant game. BGA's simplified
//   "Keep 7 out of 10" counts as a draft variant (BGA bug #195340,
//   developer Acerbic, 2025-12-03: "This is considered a simplified form
//   of drafting. Non-draft mode would be a completely random hand.").
//   The engine carries that distinction on `PublicState::draft_variant_enabled`:
//   random deals are non-draft, explicit drafted hands default to the
//   variant reading, and `draft_game::start_game_from_draft` sets it from
//   the `DraftMode` (`Deal7` = the random deal, every other mode a draft
//   variant).
// - Timing: passive / live_state — the slot opens the moment the threshold
//   occupation is played (including D085 itself reaching the count) and
//   is re-read at every capacity query; it is not a one-time grant.
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()` exactly once, and the engine wiring above
// is live for any card set that includes the definition. D085 is
// deliberately kept OUT of the default-registry deal pools by an
// exact-id exclusion in `verified_band_a_cards()` (the D024 shape):
// registering it reshuffles the protected seeded deals, and the
// paired_eval seed-778 full game then reaches an unrelated
// pending-decision pause on a MajorImprovement policy action in the
// policy runner. Pool registration is a follow-up once that seeded path
// is fixed; the scenario tests below therefore add the definition to
// their fixture set explicitly.
//
// Spec: data/bga-card-specs/D085.json — `review.status` stays
// `needs_resolution` because the recorded unresolved fields are the
// missing FORMAL vocabulary registration (`grant_residence_slot` and the
// draft-mode predicate), not the rule semantics implemented here; this
// file is not edited to flip it. Contract:
// data/bga-card-tests/D085.json (all five cases are covered below).
//
// Sources: data/bga-card-specs/D085.json `bga.references` — third-party
// BGA wiki (https://agricola.cloudfree.jp/?p=2836), the unofficial
// Agricola Revised Edition Unofficial Compendium v4.1 (6 occupations
// including Reader, or 7 in the draft variant), and BGA bug #195340
// (https://en.boardgamearena.com/bug?id=195340, developer ruling checked
// 2026-12-25), all cross-checked in docs/rule-decisions.md Lane-C Batch
// C2-3 (2026-12-14). No official Lookout erratum specific to this card
// was found; no non-official source was needed beyond those already
// recorded, and the BGA developer answer is used only for the
// draft-variant classification, with the printed threshold itself taken
// from the ledger card_text.

use crate::cards::{CardDefinition, CardKind, PostPlayDestination};

/// Returns the CardDefinition for D085 読書家 (Reader).
///
/// Occupation, no cost, no prerequisite, 0 printed points, played area,
/// and no `CardEffect`: the residence slot is live state resolved by the
/// game-level capacity helpers, not a played-card effect.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D085".to_owned(),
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
        all_per_card_definitions, card_set_for_game, verified_basic_card_set, CardKind, CardSet,
        PostPlayDestination,
    };
    use crate::draft::{cpu_pick, DraftMode};
    use crate::draft_game::{draft_setup_from_card_set, start_game_from_draft};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, House, RoundCard, Space};

    const ID: &str = "D085";

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D085.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D085.json"
    ));

    fn work(space: Space) -> Action {
        Action {
            space,
            detail: Detail::None,
        }
    }

    /// Play seat 0's queued actions for one round, filling every other
    /// placement (either seat) with a neutral space (the C010 shape).
    /// Harvests crossed along the way resolve through the same apply path
    /// as ordinary play; both seats are stocked with food by the fixture.
    fn play_round(game: &mut Game, actions: Vec<Action>) {
        let round = game.public.round;
        let mut actions = actions.into_iter();
        while game.public.round == round {
            if game.public.active_player == 0 {
                if let Some(action) = actions.next() {
                    game.apply(action).unwrap();
                    continue;
                }
            }
            let available = game.available_spaces();
            let space = [
                Space::DayLaborer,
                Space::Fishing,
                Space::GrainSeeds,
                Space::ReedBank,
                Space::ClayPit,
                Space::Forest,
            ]
            .into_iter()
            .find(|space| available.contains(space))
            .expect("neutral placement remains");
            game.apply(work(space)).unwrap();
        }
        assert!(actions.next().is_none());
    }

    fn play_occupation(game: &mut Game, card_id: &str) {
        play_round(
            game,
            vec![Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: card_id.to_owned(),
                },
            }],
        );
    }

    fn reveal_family_growth_with_room(game: &mut Game) {
        let mut guard = 0;
        while !game.public.revealed.contains(&RoundCard::FamilyGrowthWithRoom) {
            guard += 1;
            assert!(guard < 12, "FamilyGrowthWithRoom revealed by round 12");
            play_round(game, vec![]);
        }
    }

    /// The residence slot is person capacity only: with every other
    /// player field identical, the renovation quote (clay amount and
    /// reed for a two-room wooden house) and the room / unused-space
    /// scoring categories must be exactly what the same player scores
    /// and pays without D085 in the played area (spec case
    /// `D085-does-not-count-as-house-room`). The with/without clones are
    /// a counterfactual comparison for these read-only quotes only; the
    /// live game above reached its state through legal plays.
    fn assert_d085_slot_is_not_a_room(game: &Game) {
        let with_d085 = game.public.players[0].clone();
        assert_eq!(with_d085.rooms(), 2, "two physical rooms");
        let mut without_d085 = with_d085.clone();
        without_d085.played_cards.retain(|id| id != ID);

        let mut with_quote_player = with_d085.clone();
        with_quote_player.supply.set(
            Good::Clay,
            with_quote_player.supply.get(Good::Clay) + 10,
        );
        with_quote_player.supply.set(
            Good::Reed,
            with_quote_player.supply.get(Good::Reed) + 10,
        );
        let mut without_quote_player = without_d085.clone();
        without_quote_player.supply.set(
            Good::Clay,
            without_quote_player.supply.get(Good::Clay) + 10,
        );
        without_quote_player.supply.set(
            Good::Reed,
            without_quote_player.supply.get(Good::Reed) + 10,
        );
        // `work_renovation_quotes` is the ordinary-payment quote the Web
        // tender prints (`renovation_quote` alone is the B145 variant).
        let with_quotes = serde_json::to_value(crate::engine::work_renovation_quotes(
            &with_quote_player,
            &game.card_set,
        ))
        .expect("renovation quotes serialize");
        let without_quotes = serde_json::to_value(crate::engine::work_renovation_quotes(
            &without_quote_player,
            &game.card_set,
        ))
        .expect("renovation quotes serialize");
        assert_eq!(with_quotes, without_quotes, "D085 slot is not a renovation room");
        let clay_quote = with_quotes
            .as_array()
            .expect("renovation quotes are a list")
            .iter()
            .find(|quote| quote["target"] == serde_json::json!("clay"))
            .expect("two-room wooden house quotes a clay renovation");
        let ordinary = &clay_quote["ordinary"];
        assert_eq!(ordinary["material"], serde_json::json!("clay"));
        assert_eq!(ordinary["amount"], serde_json::json!(2), "2 rooms of clay");
        assert_eq!(ordinary["reed"], serde_json::json!(1));

        // Room points only become visible on a clay house; compare the
        // same clone pair there, including the unused-space category.
        let mut with_clay = with_d085.clone();
        with_clay.house = House::Clay;
        let mut without_clay = without_d085.clone();
        without_clay.house = House::Clay;
        let with_score = crate::score::score(&with_clay);
        let without_score = crate::score::score(&without_clay);
        assert_eq!(with_score.categories.get("rooms"), Some(&2));
        assert_eq!(without_score.categories.get("rooms"), Some(&2));
        assert_eq!(
            with_score.categories.get("unused"),
            without_score.categories.get("unused"),
            "the slot changes no farm tile, so unused-space scoring is unchanged"
        );
    }

    /// Two-player fixture: seat 0 holds D085 plus six plain occupations
    /// (effects/cost stripped in the fixture set only, so the Lessons
    /// plays are unconditional), seat 1 holds seven other occupations;
    /// seven minors each. Returns the game and seat 0's occupation ids in
    /// play order (D085 first). The default fixture rigs the draft flag
    /// and food after construction (see `game_with_d085_hand_inner`).
    fn game_with_d085_hand(draft_variant: bool) -> (Game, Vec<String>) {
        let (game, play_order, _, _) = game_with_d085_hand_inner(draft_variant, true);
        (game, play_order)
    }

    /// Fixture builder behind `game_with_d085_hand`, also returning the
    /// card set and explicit hands so a test can replay the recorded
    /// events from the same setup. With `rig_fixture` the draft flag and
    /// food are edited after construction (the pre-existing tests'
    /// shape); without it the game is left exactly as the explicit-hands
    /// constructor stamps it — a drafted-hand game, so
    /// `draft_variant_enabled` is already `true` — which keeps the
    /// initial snapshot honest and lets the canonical
    /// `Game::load_json` / replay path verify the reached state.
    fn game_with_d085_hand_inner(
        draft_variant: bool,
        rig_fixture: bool,
    ) -> (Game, Vec<String>, CardSet, Vec<Vec<String>>) {
        let full = card_set_for_game(2, true);
        let mut occupation_ids: Vec<String> = full
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation && card.id != ID)
            .map(|card| card.id.clone())
            .collect();
        let spare_minors: Vec<String> = full
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement)
            .map(|card| card.id.clone())
            .take(14)
            .collect();
        let seat0_occupations: Vec<String> = occupation_ids.drain(..6).collect();
        let seat1_occupations: Vec<String> = occupation_ids.drain(..7).collect();
        assert_eq!(spare_minors.len(), 14);

        let plain: std::collections::BTreeSet<String> =
            seat0_occupations.iter().cloned().collect();
        let mut definitions = full.definitions.clone();
        for definition in definitions.iter_mut() {
            if plain.contains(&definition.id) {
                definition.effects.clear();
                definition.cost.clear();
                definition.points = 0;
            }
        }
        // D085 stays out of the default deal pools (see the file header),
        // so the fixture set adds its definition explicitly.
        if !definitions.iter().any(|card| card.id == ID) {
            definitions.push(card_definition());
        }
        assert_eq!(
            definitions
                .iter()
                .find(|card| card.id == ID)
                .expect("D085 definition in fixture set"),
            &card_definition()
        );
        let set = CardSet { definitions };

        let mut seat0_hand = vec![ID.to_owned()];
        seat0_hand.extend(seat0_occupations.iter().cloned());
        seat0_hand.extend(spare_minors[..7].iter().cloned());
        let mut seat1_hand = seat1_occupations;
        seat1_hand.extend(spare_minors[7..].iter().cloned());

        let hands = vec![seat0_hand.clone(), seat1_hand];
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                seed: 3531,
                ..Config::default()
            },
            set.clone(),
            hands.clone(),
            0,
        )
        .unwrap();
        if rig_fixture {
            game.public.draft_variant_enabled = draft_variant;
            // Stock food so Lessons fees and harvest feeding never gate the
            // fixture on supply.
            for player in game.public.players.iter_mut() {
                player.supply.food = 99;
            }
        } else {
            // Explicit drafted hands are draft-variant games by
            // construction; the organic test must not rewrite the flag
            // or supply after construction, or the canonical save/replay
            // prestate checks can no longer verify the reached state.
            assert!(draft_variant, "organic fixture is the draft reading");
            assert!(game.public.draft_variant_enabled);
        }

        let mut play_order = vec![ID.to_owned()];
        play_order.extend(seat0_occupations);
        assert_eq!(seat0_hand.len(), 14);
        (game, play_order, set, hands)
    }

    /// Definition parity with the printed card, the spec and the test
    /// contract: occupation, no cost, no prerequisite, 0 printed points,
    /// played area, no CardEffect (the slot is live capacity state), and
    /// exactly one auto-collected registration that stays out of the
    /// default deal pools (the D024 shape; see the file header).
    #[test]
    fn d085_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, ID);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert!(
            definition.effects.is_empty(),
            "the residence slot is live capacity state, not a CardEffect"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D085 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "読書家");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["play"]["action"], "occupation");
        let predicate = &spec["effects"][0]["conditions"][0]["params"];
        assert_eq!(predicate["min"], 6);
        assert_eq!(predicate["draft_variant_min"], 7);
        assert_eq!(predicate["includes_this_card"], true);
        let step = &spec["effects"][0]["steps"][0]["params"];
        assert_eq!(step["kind"], "grant_residence_slot");
        assert_eq!(step["slots"], 1);
        assert_eq!(step["counts_as_house_room"], false);

        let contract: serde_json::Value =
            serde_json::from_str(TESTS).expect("D085 test contract JSON");
        let case_ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(
            case_ids,
            [
                "D085-5-occupations-no-slot",
                "D085-6-occupations-grant-slot",
                "D085-draft-variant-6-occupations-no-slot",
                "D085-draft-variant-7-occupations-grant-slot",
                "D085-does-not-count-as-house-room",
            ]
        );

        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == ID)
                .count(),
            1
        );
        let preset = verified_basic_card_set(2).expect("two-player base set");
        assert!(preset.definition(ID).is_none());
        for players in 2..=4usize {
            assert!(
                card_set_for_game(players, true).definition(ID).is_none(),
                "{players}-player default pool keeps its seeded composition"
            );
        }
        assert!(crate::registry::build_default_registry()
            .expect("default registry builds")
            .get_by_external(ID)
            .is_none());
    }

    /// D085-5-occupations-no-slot + D085-6-occupations-grant-slot +
    /// D085-does-not-count-as-house-room in a non-draft random-hand game:
    /// five played occupations (D085 included) leave capacity at the two
    /// physical rooms, and playing a sixth opens exactly one person slot
    /// that Family Growth with Room can spend — while the room count
    /// stays 2. The slot also requires D085 itself in the played area.
    #[test]
    fn d085_non_draft_sixth_occupation_opens_family_growth_with_room() {
        let (mut game, play_order) = game_with_d085_hand(false);
        assert!(!game.public.draft_variant_enabled);

        // Play D085 plus four more occupations (5 in front, D085 included).
        for card_id in &play_order[..5] {
            play_occupation(&mut game, card_id);
        }
        let player = &game.public.players[0];
        assert!(player.played_cards.iter().any(|id| id == ID));
        assert_eq!(player.played_cards.len(), 5);
        assert_eq!(player.card_points, 0);
        assert_eq!(player.rooms(), 2);
        assert_eq!(game.d085_residence_slots(player), 0);
        assert_eq!(game.effective_housing_capacity(0), 2);

        reveal_family_growth_with_room(&mut game);
        assert_eq!(game.effective_housing_capacity(0), 2);
        assert!(!game.legal_spaces().contains(&Space::FamilyGrowthWithRoom));
        let mut rejected = game.clone();
        assert!(rejected.apply(work(Space::FamilyGrowthWithRoom)).is_err());
        assert_eq!(rejected.public, game.public);

        // The sixth occupation (including D085) opens the slot at once.
        play_occupation(&mut game, &play_order[5]);
        let player = &game.public.players[0];
        assert_eq!(player.played_cards.len(), 6);
        assert_eq!(player.rooms(), 2, "the slot never adds a room tile");
        assert_eq!(game.d085_residence_slots(player), 1);
        assert_eq!(game.effective_housing_capacity(0), 3, "living capacity 3 with 2 house rooms");
        assert_eq!(game.effective_housing_capacity(1), 2);
        assert!(game.legal_spaces().contains(&Space::FamilyGrowthWithRoom));

        // Six occupations without D085 itself grant nothing.
        let mut without_d085 = game.clone();
        without_d085.public.players[0].played_cards.retain(|id| id != ID);
        without_d085.public.players[0].played_cards.push(play_order[6].clone());
        assert_eq!(without_d085.d085_residence_slots(&without_d085.public.players[0]), 0);
        assert_eq!(without_d085.effective_housing_capacity(0), 2);

        // A seventh occupation does not stack a second slot: capacity
        // stays at rooms + 1, not rooms + 2.
        play_occupation(&mut game, &play_order[6]);
        let player = &game.public.players[0];
        assert_eq!(player.played_cards.len(), 7);
        assert_eq!(game.d085_residence_slots(player), 1, "exactly one slot, never stacked");
        assert_eq!(game.effective_housing_capacity(0), 3);
        assert_eq!(player.rooms(), 2);
        assert!(game.public.players[1].played_cards.is_empty());
        assert_eq!(game.effective_housing_capacity(1), 2, "the other seat never triggers");
        assert_d085_slot_is_not_a_room(&game);

        // Spend the slot on Family Growth with Room: family 3, rooms 2.
        game.apply(work(Space::FamilyGrowthWithRoom)).unwrap();
        let player = &game.public.players[0];
        assert_eq!(player.family, 3);
        assert_eq!(player.rooms(), 2);
        assert_eq!(game.effective_housing_capacity(0), 3);
        game.validate().expect("valid game state after D085 growth");

        // The fixture rigs food and the draft flag after construction, so
        // the recorded event log no longer replays onto the reached state
        // (`Game::load_json` verifies the initial snapshot and every
        // event's prestate hash; the B025/B075 shape). Assert the
        // save-format round-trip instead: the stamped save JSON must
        // deserialize back to an identical state, flag included. The
        // organic load/replay path is covered by
        // `d085_draft_variant_flag_follows_the_selection_mode`.
        let saved = game.save_json().expect("save");
        let loaded = serde_json::from_str::<Game>(&saved).expect("deserialize the save");
        assert_eq!(loaded.public, game.public);
        assert!(!loaded.public.draft_variant_enabled);
        assert_eq!(loaded.state_hash(), game.state_hash());
        assert_eq!(loaded.integrity_hash(), game.integrity_hash());
    }

    /// D085-draft-variant-6-occupations-no-slot +
    /// D085-draft-variant-7-occupations-grant-slot: in a draft-variant
    /// game six occupations are not enough; the seventh opens the slot.
    #[test]
    fn d085_draft_variant_seventh_occupation_opens_family_growth_with_room() {
        let (mut game, play_order) = game_with_d085_hand(true);
        assert!(game.public.draft_variant_enabled);

        for card_id in &play_order[..6] {
            play_occupation(&mut game, card_id);
        }
        let player = &game.public.players[0];
        assert_eq!(player.played_cards.len(), 6);
        assert_eq!(game.d085_residence_slots(player), 0);
        assert_eq!(game.effective_housing_capacity(0), 2);

        reveal_family_growth_with_room(&mut game);
        assert!(!game.legal_spaces().contains(&Space::FamilyGrowthWithRoom));
        let mut rejected = game.clone();
        assert!(rejected.apply(work(Space::FamilyGrowthWithRoom)).is_err());
        assert_eq!(rejected.public, game.public);

        play_occupation(&mut game, &play_order[6]);
        let player = &game.public.players[0];
        assert_eq!(player.played_cards.len(), 7);
        assert_eq!(game.d085_residence_slots(player), 1);
        assert_eq!(game.effective_housing_capacity(0), 3);
        assert_eq!(player.rooms(), 2);
        assert!(game.legal_spaces().contains(&Space::FamilyGrowthWithRoom));

        game.apply(work(Space::FamilyGrowthWithRoom)).unwrap();
        assert_eq!(game.public.players[0].family, 3);
        assert_eq!(game.public.players[0].rooms(), 2);
        game.validate().expect("valid game state after D085 draft growth");

        // Same rigged-fixture save round-trip as the non-draft test
        // (B025 shape): `load_json`'s replay verification cannot
        // reconstruct post-construction fixture edits, but the flag must
        // survive the canonical save format.
        let saved = game.save_json().expect("save");
        let loaded = serde_json::from_str::<Game>(&saved).expect("deserialize the save");
        assert_eq!(loaded.public, game.public);
        assert!(loaded.public.draft_variant_enabled);
        assert_eq!(loaded.state_hash(), game.state_hash());
        assert_eq!(loaded.integrity_hash(), game.integrity_hash());
    }

    /// The selection-mode mapping behind `PublicState::draft_variant_enabled`:
    /// a plain random deal (`Deal7`) is the non-draft hand, while a
    /// completed passing draft is the draft variant (BGA bug #195340).
    #[test]
    fn d085_draft_variant_flag_follows_the_selection_mode() {
        let set = card_set_for_game(2, true);
        let config = Config {
            seed: 195340,
            ..Config::default()
        };

        let deal_setup =
            draft_setup_from_card_set(&set, DraftMode::Deal7, 2, 7, "d085-test").unwrap();
        let deal_state = deal_setup.start().unwrap();
        assert!(deal_state.is_complete());
        let dealt = start_game_from_draft(&deal_state, set.clone(), config.clone()).unwrap();
        assert!(!dealt.public.draft_variant_enabled);
        // The state handle is only read by the bridge.
        deal_state.validate_invariants().unwrap();
        // Organic constructions carry no fixture edits, so the full
        // load/replay path must round-trip and preserve the flag — for
        // the Deal7 game this also guards the initial-snapshot re-stamp
        // in `start_game_from_draft`.
        let dealt_loaded = Game::load_json(&dealt.save_json().unwrap()).unwrap();
        assert_eq!(dealt_loaded.public, dealt.public);
        assert!(!dealt_loaded.public.draft_variant_enabled);

        let draft_setup =
            draft_setup_from_card_set(&set, DraftMode::Draft77, 2, 7, "d085-test").unwrap();
        let mut draft_state = draft_setup.start().unwrap();
        let mut guard = 0;
        while !draft_state.is_complete() {
            guard += 1;
            assert!(guard < 128, "draft did not terminate");
            let token = draft_state.current_token();
            for seat in 0..draft_state.player_count {
                let obs = draft_state.observe(seat, token).unwrap();
                let commit = cpu_pick(&obs).unwrap();
                draft_state
                    .commit_pick(seat, token, commit.occupation, commit.minor)
                    .unwrap();
            }
        }
        let drafted = start_game_from_draft(&draft_state, set, config).unwrap();
        assert!(drafted.public.draft_variant_enabled);
        let drafted_loaded = Game::load_json(&drafted.save_json().unwrap()).unwrap();
        assert_eq!(drafted_loaded.public, drafted.public);
        assert!(drafted_loaded.public.draft_variant_enabled);
    }

    /// The slot requires D085 itself in the played area, and opens the
    /// moment D085 is played as the reaching occupation — not only when
    /// D085 was played first. Six played occupations without D085 grant
    /// nothing (legal plays only, no clone edit), the seventh seat is
    /// unaffected, and the slot still is not a room tile.
    #[test]
    fn d085_slot_requires_d085_itself_and_opens_when_it_is_played_last() {
        let (mut game, play_order) = game_with_d085_hand(false);

        // Five plain occupations; D085 stays in hand.
        for card_id in &play_order[1..6] {
            play_occupation(&mut game, card_id);
        }
        assert_eq!(game.public.players[0].played_cards.len(), 5);
        assert_eq!(game.d085_residence_slots(&game.public.players[0]), 0);

        // The sixth plain occupation reaches the count without the
        // carrier card in play: still no slot, growth still illegal.
        play_occupation(&mut game, &play_order[6]);
        let player = &game.public.players[0];
        assert_eq!(player.played_cards.len(), 6);
        assert!(!player.played_cards.iter().any(|id| id == ID));
        assert_eq!(game.d085_residence_slots(player), 0);
        assert_eq!(game.effective_housing_capacity(0), 2);

        reveal_family_growth_with_room(&mut game);
        assert!(!game.legal_spaces().contains(&Space::FamilyGrowthWithRoom));
        let mut rejected = game.clone();
        assert!(rejected.apply(work(Space::FamilyGrowthWithRoom)).is_err());
        assert_eq!(rejected.public, game.public);

        // D085 itself, played last through Lessons, opens the slot.
        play_occupation(&mut game, ID);
        let player = &game.public.players[0];
        assert_eq!(player.played_cards.len(), 7);
        assert!(player.played_cards.iter().any(|id| id == ID));
        assert_eq!(player.rooms(), 2, "the slot never adds a room tile");
        assert_eq!(game.d085_residence_slots(player), 1);
        assert_eq!(game.effective_housing_capacity(0), 3);
        assert_eq!(game.d085_residence_slots(&game.public.players[1]), 0);
        assert_eq!(game.effective_housing_capacity(1), 2, "the other seat never triggers");
        assert_d085_slot_is_not_a_room(&game);
        assert!(game.legal_spaces().contains(&Space::FamilyGrowthWithRoom));

        game.apply(work(Space::FamilyGrowthWithRoom)).unwrap();
        assert_eq!(game.public.players[0].family, 3);
        assert_eq!(game.public.players[0].rooms(), 2);
        game.validate().expect("valid game state after D085-last growth");

        // Rigged-fixture save round-trip (same shape as the non-draft
        // test above); the organic canonical path is the next test.
        let saved = game.save_json().expect("save");
        let loaded = serde_json::from_str::<Game>(&saved).expect("deserialize the save");
        assert_eq!(loaded.public, game.public);
        assert_eq!(loaded.state_hash(), game.state_hash());
        assert_eq!(loaded.integrity_hash(), game.integrity_hash());
    }

    /// One organic round for the canonical-replay test: seat 0 plays
    /// `seat0_first` (a Lessons occupation or the growth space) as its
    /// first placement and a food-yielding neutral space as its second;
    /// the other seat only takes non-food accumulation spaces via
    /// `Detail::None` placements, so no card effect other than the
    /// played occupations themselves can intervene.
    fn play_organic_round(game: &mut Game, seat0_first: Option<Action>) {
        let round = game.public.round;
        let mut seat0_first = seat0_first;
        while game.public.round == round {
            if game.public.active_player == 0 {
                if let Some(action) = seat0_first.take() {
                    game.apply(action).unwrap();
                    continue;
                }
            }
            let available = game.available_spaces();
            let space = if game.public.active_player == 0 {
                [
                    Space::DayLaborer,
                    Space::Fishing,
                    Space::GrainSeeds,
                    Space::Forest,
                    Space::ClayPit,
                    Space::ReedBank,
                ]
                .into_iter()
                .find(|space| available.contains(space))
                .expect("seat 0 neutral placement remains")
            } else {
                [
                    Space::Forest,
                    Space::ClayPit,
                    Space::ReedBank,
                    Space::GrainSeeds,
                    Space::Copse,
                    Space::Grove,
                    Space::Hollow,
                    Space::WesternQuarry,
                ]
                .into_iter()
                .find(|space| available.contains(space))
                .expect("other seat neutral placement remains")
            };
            game.apply(work(space)).unwrap();
        }
    }

    /// Canonical save -> reload -> event replay for a game that reached
    /// the D085 slot and spent it, built with the existing explicit-hands
    /// test deal and left completely unedited after construction: no
    /// flag rewrite (explicit drafted hands are draft-variant by
    /// construction), no supply stocking — Lessons fees and harvest
    /// feeding are paid from food earned through legal neutral
    /// placements. Threshold in this mode is seven: at six played
    /// occupations growth is rejected with the state unchanged, the
    /// seventh occupation (played through Lessons) opens exactly one
    /// slot, and growth then nets family 2 -> 3 with rooms still 2.
    #[test]
    fn d085_organic_draft_game_canonical_save_replay_and_growth() {
        let (mut game, play_order, set, hands) = game_with_d085_hand_inner(true, false);
        assert!(game.public.draft_variant_enabled);
        assert_eq!(
            game.public.players[0].supply.food, 2,
            "start-player food only: nothing was stocked after construction"
        );

        let mut next_occupation = 0usize;
        let mut asserted_below_threshold = false;
        let mut guard = 0;
        while game.public.players[0].family < 3 {
            guard += 1;
            assert!(guard < 16, "organic D085 growth happens within the game length");
            let played = game.public.players[0].played_cards.len();
            let revealed = game.public.revealed.contains(&RoundCard::FamilyGrowthWithRoom);
            if played == 6 && revealed && !asserted_below_threshold {
                assert_eq!(game.d085_residence_slots(&game.public.players[0]), 0);
                assert_eq!(game.effective_housing_capacity(0), 2);
                assert!(!game.legal_spaces().contains(&Space::FamilyGrowthWithRoom));
                let mut rejected = game.clone();
                assert!(rejected.apply(work(Space::FamilyGrowthWithRoom)).is_err());
                assert_eq!(rejected.public, game.public);
                asserted_below_threshold = true;
            }
            let seat0_first = if played == 7 && revealed {
                assert!(
                    game.legal_spaces().contains(&Space::FamilyGrowthWithRoom),
                    "slot must make growth legal at the draft threshold"
                );
                Some(work(Space::FamilyGrowthWithRoom))
            } else if played < 6 || (played == 6 && asserted_below_threshold) {
                let action = Action {
                    space: Space::Lessons,
                    detail: Detail::PlayOccupation {
                        card_id: play_order[next_occupation].clone(),
                    },
                };
                next_occupation += 1;
                Some(action)
            } else {
                // Six occupations played but growth not yet asserted
                // below threshold, or the threshold occupation is in
                // and the growth space is not revealed yet: bank food
                // with neutral placements this round.
                None
            };
            play_organic_round(&mut game, seat0_first);
        }
        assert!(asserted_below_threshold, "the six-occupation rejection was checked");
        assert_eq!(next_occupation, 7, "all seven occupations reached through Lessons");

        let player = &game.public.players[0];
        assert_eq!(player.played_cards.len(), 7);
        assert!(player.played_cards.iter().any(|id| id == ID));
        assert_eq!(player.family, 3, "net family growth through the slot");
        assert_eq!(player.rooms(), 2);
        assert_eq!(game.d085_residence_slots(player), 1);
        assert_eq!(game.effective_housing_capacity(0), 3);
        assert_eq!(game.d085_residence_slots(&game.public.players[1]), 0);
        assert_eq!(game.effective_housing_capacity(1), 2);
        assert!(game.public.draft_variant_enabled);
        game.validate().expect("valid organic state after D085 growth");
        assert_d085_slot_is_not_a_room(&game);

        // Canonical path: save -> load (which replays and verifies every
        // event) and an independent replay from the recorded setup must
        // both reproduce the reached public state and hashes exactly.
        let loaded = Game::load_json(&game.save_json().unwrap()).unwrap();
        assert_eq!(loaded.public, game.public);
        assert!(loaded.public.draft_variant_enabled);
        assert_eq!(loaded.state_hash(), game.state_hash());
        assert_eq!(loaded.integrity_hash(), game.integrity_hash());

        let replayed = Game::replay_with_setup_and_start_player(
            game.config.clone(),
            set,
            Some(hands),
            Some(0),
            &game.log.events,
        )
        .unwrap();
        assert_eq!(replayed.public, game.public);
        assert!(replayed.public.draft_variant_enabled);
        assert_eq!(replayed.state_hash(), game.state_hash());
        assert_eq!(replayed.integrity_hash(), game.integrity_hash());
    }
}
