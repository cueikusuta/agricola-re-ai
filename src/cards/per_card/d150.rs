// D150 信仰深い配偶者 (Godly Spouse) - per-card definition (Issue #3446).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (source of truth: data/bga-card-base-ledger.csv row D150
// `card_text`): 「家族を増やす」アクションを、このラウンドであなたが配置する
// 2番目の人物で行うたび、最初の人物を家に戻す。
// ("When you perform the Family Growth action with the 2nd person placed
// this round, return the 1st person placed this round home.")
//
// Identity (ledger row + data/bga-card-specs/D150.json): occupation, no play
// cost, no printed prerequisite (ledger `cost`/`prerequisite` columns are
// `none`), 0 printed points, `post_play = played_area`. Printed for 4
// players only (ledger `eligible_2/3: no`, `eligible_4: yes`; Consul Dirigens
// eligibility), declared as the leading
// `Prerequisite { MinimumPlayers(4) }` exactly like D155 黒檀細工職人 — the
// deal pool takes player-count eligibility from the ledger columns, and the
// prerequisite records the same rule on the definition itself.
//
// Effect: when the owner performs the 「家族を増やす」 (Wish for Children)
// action with their 2nd worker placed that round, the 1st worker placed this
// round is returned home (VacateSpace — the vacated space is released and
// may be used again this round). Recalling from MeetingPlace is forbidden
// (BGA bug #118212/#193508, fixed 2026-07-31, first confirmed in the D093/D094
// implementation). At most one return per round per owner. The engine
// dispatch lives inline in `src/engine/card_hooks.rs::apply_post_work_card_effects`
// (Commit mode only), because the effect needs the just-placed worker's
// round-1 placement ordinal and the pre-placement worker counter; registry
// proxy arms keep the generic scan inert. The effect is 4-player-only, so at
// 2/3 players the definition never projects (the trailing run keeps the
// card out of the deal pool).
//
// Rulings (recorded as the PR-background reading, not new canon):
// - Eligibility is Consul Dirigens `yes` for 4-player games only (ledger /
//   spec / printed set, cross-checked against agricola.cloudfree.jp
//   ?p=2771, third-party wiki, checked 2026-11-14). The eligibility is
//   declared with the leading `MinimumPlayers(4)` prerequisite.
// - "Return home" follows the same mid-round retrieval vocabulary as D093/D094
//   (`ReturnHomeSpacePolicy::VacateSpace`): the space empties once nobody is
//   left in it and may be used again the same round. The MeetingPlace recall
//   ban is the same one D093/D094 apply.
// - "Once per round" is tracked via the existing once-per-round cap
//   (`card_uses["D150:once_per_round:{player}"]`), consistent with how the
//   engine tracks other per-round caps.
// - "2nd person placed this round" means the owner's 2nd `workers_placed`
//   this round, i.e. the worker that is this round's 2nd worker for the
//   owner (`workers_placed[player] + 1 == 2` in the Commit branch, before
//   the commit increments the counter). This is the printed reading: the
//   round's first worker placed may return later in the same round.
// - Family Growth from any source counts: the two printed Wish-for-Children
//   spaces (FamilyGrowthWithRoom, FamilyGrowthNoRoom) or a card effect that
//   grew the family during the owner's second placement of the round
//   (2026-12-27 ruling). The source is irrelevant, but the card's condition
//   still requires the 2nd worker placed this round; the engine compares
//   the pre-action family count with the current one. ModestFamilyGrowth
//   is a 2-player-only action, so it cannot coexist with D150's 4-player
//   eligibility.
//
// Spec: data/bga-card-specs/D150.json (review status bga_checked), contract:
// data/bga-card-tests/D150.json.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};

/// Returns the CardDefinition for D150 信仰深い配偶者 (Godly Spouse).
///
/// Occupation, no cost, 0 printed points; the leading
/// `MinimumPlayers(4)` prerequisite records the ledger's 4-player-only
/// eligibility. The actual effect rides the inline post-work engine hook.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D150".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4),
            },
            CardEffect::ReturnFirstPersonOnSecondFamilyGrowth,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, default_registry, CardDefinition, CardEffect,
        CardKind, CardRequirement, CardSet, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{
        Config, Game, RoundCard, Space, Tile,
    };

    const CARD: &str = "D150";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D150.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D150.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d150_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::ReturnFirstPersonOnSecondFamilyGrowth,
            ] => {}
            other => panic!("unexpected D150 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D150 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "信仰深い配偶者");
        assert_eq!(spec["identity"]["name_en"], "Godly Spouse");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(
            spec["bga"]["eligibility"],
            serde_json::json!({"2": "no", "3": "no", "4": "yes"})
        );
        assert_eq!(spec["post_play"]["destination"], "played_area");

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("D150 contract");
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
                "D150-family-growth-2nd-person-returns-1st",
                "D150-family-growth-1st-person-no-effect",
                "D150-other-action-no-effect",
                "D150-second-family-growth-same-round",
                "D150-card-effect-family-growth-returns-1st",
            ],
        );
    }

    // ---------------- auto-registration / pool ----------------

    #[test]
    fn d150_is_collected_into_the_generated_per_card_registration() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains:
        // exactly one D150 reaches the default registry and the 4-player
        // deal pool, while the printed 2-/3-player ineligibility keeps it
        // out of the smaller pools.
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        assert_eq!(
            all_per_card_definitions()
                .into_iter()
                .find(|card| card.id == CARD)
                .expect("D150 in the per-card collector"),
            card_definition()
        );
        let registry = default_registry();
        let entry = registry
            .get_by_external(CARD)
            .expect("D150 in default registry");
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

    /// A four-player game with D150 in seat 0's played area (the printed
    /// eligibility is 4 players only). The set is padded with inert cards so
    /// `CardSet::validate` and the deal stay deterministic. Seat 0 gets
    /// three rooms (capacity 3) so it can grow once, and is made family 2 at
    /// round start, with its work quota set to 2 by hand (the round-start
    /// quota is taken from the family in effect at `Game::with_cards` time,
    /// before this test shrinks it).
    fn setup() -> Game {
        let mut definitions = vec![card_definition()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            for i in 0..28 {
                definitions.push(CardDefinition {
                    id: format!("PAD_{kind:?}_{i}"),
                    kind,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    use_limit: None,
                    post_play: PostPlayDestination::PlayedArea,
                });
            }
        }
        // A021-style after-Build-Rooms family growth, used by the
        // source-agnostic D150 regression below.
        definitions.push(CardDefinition {
            id: "PAD_FamilyGrowth".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerSpaceFamilyGrowth {
                space: Space::FarmExpansion,
                food_amount: 1,
            }],
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
        });
        let mut game = Game::with_cards(
            Config {
                players: 4,
                seed: 150,
                additional_action_space_enabled: false,
            },
            CardSet { definitions },
        )
        .expect("4p D150 game setup");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.players[0].played_cards.push(CARD.into());
        game.public.players[0].family = 2;
        game.public.work_quota[0] = 2;
        for cell in [1usize, 2, 6] {
            game.public.players[0].farm[cell].tile = Tile::Room;
        }
        game.public.active_player = 0;
        game
    }

    /// A Forest-placement that the D150 mechanism can return: the 1st worker
    /// placed this round and occupied `Space::Forest`, and a later 2nd
    /// placement on the revealed FamilyGrowthWithRoom space.
    fn place_first_on_forest(game: &mut Game) {
        assert_eq!(game.public.active_player, 0);
        assert!(
            game.available_spaces().contains(&Space::Forest),
            "Forest must be available for the first placement"
        );
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("the first placement must succeed");
        assert_eq!(game.public.active_player, 1, "turn rotates after each placement");
    }

    /// The 2nd placement: FamilyGrowthWithRoom for seat 0 (after the turn
    /// rotated to seat 0).
    fn place_second_on_family_growth(game: &mut Game) {
        game.public.active_player = 0;
        assert!(
            game.available_spaces().contains(&Space::FamilyGrowthWithRoom),
            "FamilyGrowthWithRoom must be available for the 2nd placement"
        );
        game.apply(Action {
            space: Space::FamilyGrowthWithRoom,
            detail: Detail::None,
        })
        .expect("the 2nd placement (family growth) must succeed");
    }

    /// Reveal the round cards in stage order up to and including `last`,
    /// keeping the revealed / hidden partition exact and `public.round`
    /// equal to the number of revealed cards: `Game::validate` (and so
    /// save/load) requires both and rejects anything else with
    /// "round/revealed count mismatch". Returns the round now in play.
    fn reveal_round_cards_through(game: &mut Game, last: RoundCard) -> u8 {
        let mut revealed = game.public.revealed.clone();
        for round_card in RoundCard::ALL {
            if !revealed.contains(&round_card) {
                revealed.push(round_card);
            }
            if round_card == last {
                break;
            }
        }
        assert!(
            revealed.contains(&last),
            "the fixture must reveal {last:?} through the stage-order prefix"
        );
        game.public.round = revealed.len() as u8;
        game.public.revealed = revealed.clone();
        game.hidden_round_deck
            .retain(|card| !revealed.contains(card));
        assert_eq!(
            game.public.revealed.len(),
            usize::from(game.public.round),
            "the fixture keeps revealed.len() == round"
        );
        game.public.round
    }

    fn cap_key() -> String {
        "D150:once_per_round:0".to_owned()
    }

    /// Contract case D150-family-growth-2nd-person-returns-1st: the 2nd
    /// worker placed on a Family Growth space grows the family (+1) and
    /// returns the 1st worker home, leaving only the 2nd worker net placed
    /// and the first worker's previous space vacated and re-usable.
    #[test]
    fn d150_second_worker_on_family_growth_returns_the_first_worker() {
        let mut game = setup();
        let round = reveal_round_cards_through(&mut game, RoundCard::FamilyGrowthWithRoom);
        place_first_on_forest(&mut game);
        assert_eq!(game.public.players[0].family, 2);
        assert_eq!(game.public.workers_placed[0], 1);
        assert!(game.public.used.contains(&Space::Forest));

        place_second_on_family_growth(&mut game);

        assert_eq!(
            game.public.players[0].family, 3,
            "the growth must commit: the family goes from 2 to 3"
        );
        assert_eq!(
            game.public.workers_placed[0], 1,
            "the 1st worker returned home leaves the 2nd net placed"
        );
        assert!(
            !game.public.used.contains(&Space::Forest),
            "the returned worker's space must be released for reuse this round"
        );
        assert!(
            !game.public.used_by_player[0].contains(&Space::Forest),
            "the returned worker's per-player used set must be released"
        );
        assert!(
            !game.public.space_occupants.contains_key(&Space::Forest),
            "the returned worker's space must no longer be occupied"
        );
        assert!(
            game.public.card_uses.contains_key(&cap_key()),
            "the once-per-round cap must be recorded after the firing"
        );
        assert_eq!(
            game.public.round, round,
            "the round continues: worker placement is not complete"
        );
    }

    /// Contract case D150-family-growth-1st-person-no-effect: the FIRST worker
    /// placed on a Family Growth space must not trigger the return — the
    /// effect fires only with the 2nd person.
    #[test]
    fn d150_first_worker_on_family_growth_is_a_no_op() {
        let mut game = setup();
        reveal_round_cards_through(&mut game, RoundCard::FamilyGrowthWithRoom);
        place_second_on_family_growth(&mut game);

        assert_eq!(game.public.players[0].family, 3);
        assert_eq!(
            game.public.workers_placed[0], 1,
            "the 1st worker is not returned"
        );
        assert!(
            !game.public.card_uses.contains_key(&cap_key()),
            "no return effect fires for the 1st person"
        );
    }

    /// Contract case D150-other-action-no-effect: the 2nd worker placed on a
    /// non-Family-Growth space must not trigger the return.
    #[test]
    fn d150_second_worker_on_other_space_is_a_no_op() {
        let mut game = setup();
        reveal_round_cards_through(&mut game, RoundCard::FamilyGrowthWithRoom);
        place_first_on_forest(&mut game);
        game.public.accumulations.insert(Space::ReedBank, 1);
        game.public.active_player = 0;
        let before_reed = game.public.players[0].supply.reed;
        game.apply(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .expect("the 2nd placement (Reed Bank) must succeed");

        assert_eq!(game.public.players[0].family, 2, "no growth happened");
        assert_eq!(
            game.public.workers_placed[0], 2,
            "no worker is returned"
        );
        assert!(!game.public.card_uses.contains_key(&cap_key()));
        assert_eq!(
            game.public.players[0].supply.reed,
            before_reed + 1,
            "the plain accumulation placement still pays the pile"
        );
    }

    /// Contract case D150-second-family-growth-same-round: when the 2nd
    /// family growth of the round is used (the 1st worker returned home, a
    /// second revealed Family Growth space committed), the effect must NOT
    /// fire a second time — the round cap is recorded and no worker is
    /// returned and no space is released.
    #[test]
    fn d150_second_family_growth_same_round_does_not_refire() {
        let mut game = setup();
        let round = reveal_round_cards_through(&mut game, RoundCard::FamilyGrowthNoRoom);
        place_first_on_forest(&mut game);
        place_second_on_family_growth(&mut game);
        assert_eq!(game.public.players[0].family, 3);
        assert!(game.public.card_uses.contains_key(&cap_key()));
        // Round continues (2 workers' worth of not-yet-committed workers
        // left): the returned 1st worker is back home and the FG space is
        // committed to the 2nd worker. Remaining = quota (2) - placed (1) = 1.
        assert_eq!(game.public.workers_placed[0], 1);
        assert_eq!(game.public.round, round);

        // The returned 1st worker is placeable again. As the round's 2nd
        // Family Growth (3rd person of the round in ordinal terms — the
        // engine ordinal is recomputed from the current placed count, so
        // this placement is ordinal 2 because the returned worker was
        // already netted out), the cap must keep the effect inert.
        game.public.active_player = 0;
        assert!(
            game.available_spaces().contains(&Space::FamilyGrowthNoRoom),
            "the 2nd revealed Family Growth space must be available"
        );
        game.apply(Action {
            space: Space::FamilyGrowthNoRoom,
            detail: Detail::None,
        })
        .expect("the 2nd family growth must succeed");

        assert_eq!(
            game.public.players[0].family, 4,
            "the 2nd family growth still grows the family"
        );
        assert_eq!(
            game.public.workers_placed[0], 2,
            "no worker is returned a second time: the FG-NoRoom worker is net placed"
        );
        assert!(
            !game.public.used.contains(&Space::Forest),
            "the 1st worker's space stays released (no re-fire to release it again)"
        );
        assert!(
            game.public.card_uses.contains_key(&cap_key()),
            "the cap key is recorded exactly once so the round's cap holds"
        );

        // Round-trips through the save format with the same state hash. The
        // fixture reaches this position with direct setup edits (D150 already
        // on the table, the family and rooms set by hand, the revealed round
        // cards swapped in), which the organic replay verification inside
        // `Game::load_json` cannot reconstruct: every recorded event's
        // prestate hash covers those rigging edits. Like the B025 fixture, the
        // round-trip is therefore asserted through the canonical save path
        // itself (the save_json / deserialize idiom the web save path uses).
        let saved = game.save_json().expect("save");
        let restored = serde_json::from_str::<Game>(&saved).expect("deserialize the save");
        assert_eq!(
            restored.state_hash(),
            game.state_hash(),
            "save/reload preserves state hash"
        );
        assert_eq!(
            restored.integrity_hash(),
            game.integrity_hash(),
            "save/reload preserves the integrity hash"
        );
    }

    /// Meeting-place recall (BGA bug #118212/#193508): when the 1st worker
    /// placed this round is on MeetingPlace, the return is forbidden even
    /// when the 2nd worker performs a family growth — the family grows (3)
    /// but the 1st worker stays on MeetingPlace and the cap is not recorded.
    #[test]
    fn d150_first_worker_on_meeting_place_is_a_no_op() {
        let mut game = setup();
        reveal_round_cards_through(&mut game, RoundCard::FamilyGrowthWithRoom);
        let minor = game.cards.hands[0]
            .iter()
            .find(|id| id.starts_with("PAD_MinorImprovement"))
            .expect("a PAD minor in seat 0's hand")
            .clone();
        assert_eq!(game.public.active_player, 0);
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: minor.clone(),
            },
        })
        .expect("the first placement (meetplace minor) must succeed");
        assert_eq!(game.public.workers_placed[0], 1);

        place_second_on_family_growth(&mut game);

        assert_eq!(game.public.players[0].family, 3);
        assert_eq!(
            game.public.workers_placed[0], 2,
            "the Meeting-Placed 1st worker is NOT returned"
        );
        assert!(
            game.public.used.contains(&Space::MeetingPlace),
            "the Meeting-Place space is still used and the minor is still played"
        );
        assert!(
            game.public.used_by_player[0].contains(&Space::MeetingPlace),
            "the Meeting-Place space is still in seat 0's used set"
        );
        assert!(
            !game.public.card_uses.contains_key(&cap_key()),
            "the forbidden recall must not consume the round cap"
        );
    }

    /// Engine-side flow: with D150 played in a four-player game, the 2nd
    /// Family Growth worker returns the 1st worker home, including the
    /// `workers_placed` bookkeeping that the round-end check reads. The
    /// returned worker is available again and the round continues (no
    /// harvest fires while the placement phase is still running).
    #[test]
    fn d150_returned_worker_is_available_again_and_the_round_continues() {
        let mut game = setup();
        let round = reveal_round_cards_through(&mut game, RoundCard::FamilyGrowthWithRoom);
        place_first_on_forest(&mut game);
        place_second_on_family_growth(&mut game);

        assert_eq!(game.public.workers_placed[0], 1);
        assert_eq!(game.public.work_quota[0], 2);
        assert!(
            game.public.revealed.contains(&RoundCard::FamilyGrowthWithRoom),
            "the round's FG space remains in play"
        );

        // The returned 1st worker may be placed again on the released
        // Forest space; this is the "available for reuse" reading of the
        // printed effect. The accumulation pile is empty, so no wood is
        // granted — the placement itself is the assertion.
        game.public.active_player = 0;
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("the returned worker's space is available again");
        assert_eq!(
            game.public.workers_placed[0], 2,
            "the returned 1st worker is net placed again alongside the 2nd worker"
        );
        assert_eq!(
            game.public.round, round,
            "the round continues after the return and the re-placement"
        );
    }

    /// Contract case D150-card-effect-family-growth-returns-1st: a card
    /// effect that grows the family during the 2nd person's action (an
    /// A021-style after-Build-Rooms growth, with no Family Growth action
    /// space) still returns the 1st person home per the 2026-12-27 ruling.
    #[test]
    fn d150_card_effect_family_growth_on_the_second_worker_returns_the_first() {
        let mut game = setup();
        game.public.players[0]
            .played_cards
            .push("PAD_FamilyGrowth".to_owned());
        game.public.players[0].supply.wood = 20;
        game.public.players[0].supply.reed = 20;
        place_first_on_forest(&mut game);
        game.public.active_player = 0;
        let cell = game
            .detail_hints(Space::FarmExpansion)
            .room_cells
            .first()
            .copied()
            .expect("a Build Rooms room site must be available");
        game.apply(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![cell],
                stables: vec![],
            },
        })
        .expect("the card-effect growth action must succeed");

        assert_eq!(
            game.public.players[0].family, 3,
            "the card effect grew the family"
        );
        assert_eq!(
            game.public.workers_placed[0], 1,
            "the 1st worker returned home leaves the 2nd net placed"
        );
        assert!(
            !game.public.used.contains(&Space::Forest),
            "the returned worker's space must be released for reuse this round"
        );
        assert!(
            game.public.card_uses.contains_key(&cap_key()),
            "the once-per-round cap must be recorded after the firing"
        );
    }
}
