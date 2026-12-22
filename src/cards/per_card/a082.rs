// A082 労働証明書 (Work Certificate) - per-card definition (Issue #2852, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};

/// Returns the CardDefinition for A082 労働証明書 (Work Certificate).
///
/// Minor improvement, no cost, 0 printed points, prerequisite at least 3
/// occupations (ledger `data/bga-card-base-ledger.csv` row A082; printed
/// body: 「アクションスペースを使うたびに、その後で建設資材が4つ以上ある
/// 建設資材の累積スペース1か所から建設資材を1つ取れる。」). After EACH
/// action-space use by the owner the owner may take 1 building resource
/// (wood/clay/reed/stone) from one building-resource accumulation space that
/// still holds at least 4 building resources.
///
/// Implementation adds the card-specific effect
/// `CardEffect::AfterWorkerOptionalTakeBuildingResource` to the existing
/// after-worker vocabulary and wires it through the A137 川辺の羊飼い
/// optional-take family (trigger gate `card_events::conditions`, dispatch
/// `card_events::resolve::resolve_after_worker`, handler
/// `card_events::worker::handle_after_worker_optional_take_building_resource`,
/// pause via `PendingKind::Custom`, one-shot headless default in
/// `pending::PendingKind::default_resolution`, take applied at
/// `model::pending_resume` resolution). The threshold is evaluated AFTER the
/// ordinary action resolved (「その後で」), so a just-used accumulation
/// space — emptied by its own action — never qualifies; candidate counts
/// read the public native accumulations the after-worker dispatcher threads
/// (the A137/A140 precedent; heterogeneous `space_extra_goods` piles are not
/// counted). The printed choice of whether to take, and from which space,
/// pauses with the qualifying candidates in canonical space order plus the
/// deterministic default choice (fullest pile, canonical-order tie-break —
/// the A003 substitution family); the headless path takes the default
/// because the take is free, an interactive decline changes nothing, and the
/// take moves at `apply_pending_resolution` so replay/resume never grants
/// twice.
///
/// Spec: data/bga-card-specs/A082.json, test contract:
/// data/bga-card-tests/A082.json. The ledger keeps
/// `implementation_status: not_started` for this wave and the spec JSON must
/// match the ledger (`scripts/validate_bga_card_specs.py`), so the status
/// flip is left to the batch step that owns the ledger CSV.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A082".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(3),
            },
            CardEffect::AfterWorkerOptionalTakeBuildingResource {
                min_building_resources: 4,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        can_play, card_set_for_game, CardEffect, CardKind, CardRequirement, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::harvest::SimpleHarvestDetails;
    use crate::model::{Config, Game, Good, Player, Space};

    const CARD: &str = "A082";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A082.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A082.json"
    ));

    /// The building-resource accumulation spaces that exist on a 2-player
    /// board (the quarries and Hollow join at higher counts; the tests run on
    /// the 2-player fixture).
    const TWO_PLAYER_BUILDING_SPACES: [Space; 5] = [
        Space::Forest,
        Space::Copse,
        Space::Grove,
        Space::ClayPit,
        Space::ReedBank,
    ];

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn a082_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "A082");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert!(definition.cost.is_empty(), "A082 has no play cost");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(3),
            }, CardEffect::AfterWorkerOptionalTakeBuildingResource {
                min_building_resources: 4,
            }] => {}
            other => panic!("unexpected A082 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A082 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(
            spec["play"]["prerequisites"],
            serde_json::json!([{ "predicate": "at_least_occupations", "params": { "n": 3 } }])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_worker_space");
        assert_eq!(
            effect["conditions"][0]["predicate"],
            "accumulation_at_least"
        );
        assert_eq!(
            effect["conditions"][0]["params"]["space"],
            "any_building_resource_space"
        );
        assert_eq!(effect["conditions"][0]["params"]["n"], 4);
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["snapshot"], "after_event");
        assert_eq!(effect["decision_owner"], "owner");
        let step = &effect["steps"][0]["params"];
        assert_eq!(step["kind"], "take_good_from_accumulation");
        assert_eq!(step["good_type"], "building_resource");
        assert_eq!(step["amount"], 1);
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("A082 contract");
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
        for required in [
            "A082-normal",
            "A082-not-triggered",
            "A082-boundary",
            "A082-normal-action-drains-space",
        ] {
            assert!(contract.contains(&required), "{required} must stay");
        }
    }

    #[test]
    fn a082_is_collected_into_the_game_card_set() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains:
        // the registered game set must therefore contain A082 at every count.
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("A082 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
        }
    }

    // ---------------- play path ----------------

    /// 職業3 prerequisite: fewer than 3 played occupations refuses the play.
    #[test]
    fn a082_requires_three_occupations_to_play() {
        let set = card_set_for_game(2, true);
        let def = set.definition(CARD).expect("A082 in the 2-player pool");
        let mut player = Player::new(0, 0);
        player.supply.set(Good::Wood, 5);
        assert!(
            !can_play(&set, def, &player, 5, 0),
            "no played occupations must refuse the play"
        );
        player.played_cards = vec!["A099".to_owned(), "A101".to_owned()];
        assert!(
            !can_play(&set, def, &player, 5, 0),
            "two played occupations must refuse the play"
        );
        player.played_cards.push("A106".to_owned());
        assert!(
            can_play(&set, def, &player, 5, 0),
            "three played occupations must allow the play"
        );
    }

    /// A 2-player game with A082 in seat 0's hand and seat 0 starting.
    fn game_with_a082_in_hand() -> Game {
        let cards = card_set_for_game(2, true);
        assert!(
            cards.definition(CARD).is_some(),
            "A082 must join the 2-player pool"
        );
        let mut hands = vec![vec![CARD.to_owned()], Vec::new()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut source = cards
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != CARD);
            for (seat, hand) in hands.iter_mut().enumerate() {
                let reserved = usize::from(seat == 0 && kind == CardKind::MinorImprovement);
                hand.extend(source.by_ref().take(7 - reserved).map(|c| c.id.clone()));
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            cards,
            hands,
            0,
        )
        .expect("game setup")
    }

    fn play_a082() -> Action {
        Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        }
    }

    /// Overwrites every 2-player building-resource accumulation with the
    /// given count (unlisted spaces drop to 0), so each test pins the full
    /// candidate landscape instead of relying on setup defaults.
    fn set_accumulations(game: &mut Game, counts: &[(Space, u32)]) {
        for space in TWO_PLAYER_BUILDING_SPACES {
            let count = counts
                .iter()
                .find(|(space_with, _)| space_with == &space)
                .map(|(_, count)| *count)
                .unwrap_or(0);
            if count == 0 {
                game.public.accumulations.remove(&space);
            } else {
                game.public.accumulations.insert(space, count);
            }
        }
    }

    /// Seats the three prerequisite occupations on the owner without a play
    /// action (A099/A101 end-game bonuses and A106's harvest-field gains stay
    /// dormant on the work actions these tests take).
    fn seat_prerequisite_occupations(game: &mut Game) {
        game.public.players[0].played_cards =
            vec!["A099".to_owned(), "A101".to_owned(), "A106".to_owned()];
    }

    /// Seats A082 in the owner's played area without a play action. A real
    /// play is a full turn: `apply` ends with `next_worker_or_round`, so the
    /// active player advances to seat 1 and the follow-up action-space use
    /// would no longer be the owner's own use. The play path itself stays
    /// covered by `a082_real_play_pays_nothing_and_grants_nothing` and
    /// `a082_the_play_action_itself_offers_the_take`.
    fn seat_a082(game: &mut Game) {
        game.public.players[0].played_cards.push(CARD.to_owned());
    }

    /// Real move path: the play pays nothing and grants nothing immediately
    /// (no qualifying pile at MeetingPlace time), and A082 lands in the
    /// played area.
    #[test]
    fn a082_real_play_pays_nothing_and_grants_nothing() {
        let mut game = game_with_a082_in_hand();
        seat_prerequisite_occupations(&mut game);
        set_accumulations(&mut game, &[]); // every pile below 4

        game.apply(play_a082())
            .expect("A082 playable with three occupations");

        let owner = &game.public.players[0];
        assert!(owner.played_cards.iter().any(|id| id == CARD));
        assert!(!game.cards.hands[0].iter().any(|id| id == CARD));
        for good in [Good::Wood, Good::Clay, Good::Reed, Good::Stone] {
            assert_eq!(
                owner.supply.get(good),
                0,
                "{good:?} must not move on the play itself"
            );
        }
        assert!(!game.has_pending(), "no qualifying pile, no offer");
    }

    /// Contract A082-normal: with Forest at exactly 4 building resources, the
    /// Day Laborer use afterwards offers the take; confirming moves 1 wood
    /// from Forest into the owner's supply (forest 4 -> 3).
    #[test]
    fn a082_normal_takes_one_wood_from_forest_after_day_laborer() {
        let mut game = game_with_a082_in_hand();
        seat_prerequisite_occupations(&mut game);
        set_accumulations(&mut game, &[]);
        seat_a082(&mut game);
        set_accumulations(&mut game, &[(Space::Forest, 4)]);

        game.apply_with_plans(
            Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("Day Laborer succeeds");
        let pending = game
            .pending
            .clone()
            .expect("a 4+ pile offers the optional take");
        assert_eq!(
            pending.context.get("type").and_then(|v| v.as_str()),
            Some("after_worker_optional_take_building_resource")
        );
        assert_eq!(pending.player, 0);
        assert_eq!(
            game.public.players[0].supply.get(Good::Wood),
            0,
            "nothing moves before the owner answers"
        );
        assert_eq!(
            game.public.accumulations.get(&Space::Forest).copied(),
            Some(4)
        );

        game.resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": true }),
        })
        .expect("confirming the A082 take resolves");

        assert_eq!(game.public.players[0].supply.get(Good::Wood), 1);
        assert_eq!(
            game.public.accumulations.get(&Space::Forest).copied(),
            Some(3),
            "exactly one wood leaves the Forest"
        );
        assert!(!game.has_pending());
    }

    /// Contract A082-not-triggered: with every building-resource accumulation
    /// at 3 the offer never appears.
    #[test]
    fn a082_no_offer_when_every_pile_holds_three() {
        let mut game = game_with_a082_in_hand();
        seat_prerequisite_occupations(&mut game);
        set_accumulations(&mut game, &[]);
        seat_a082(&mut game);
        let threes: Vec<(Space, u32)> =
            TWO_PLAYER_BUILDING_SPACES.iter().map(|s| (*s, 3)).collect();
        set_accumulations(&mut game, &threes);

        game.apply_with_plans(
            Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("Day Laborer succeeds");

        assert!(
            !game.has_pending(),
            "no accumulation space holds 4+ building resources"
        );
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 0);
    }

    /// Contract A082-boundary: the used Reed Bank (5 reeds) empties through
    /// its normal action and must NOT qualify; the offer names Forest (4)
    /// only, and confirming takes the wood from there.
    #[test]
    fn a082_boundary_used_reed_bank_is_excluded_forest_qualifies() {
        let mut game = game_with_a082_in_hand();
        seat_prerequisite_occupations(&mut game);
        set_accumulations(&mut game, &[]);
        seat_a082(&mut game);
        set_accumulations(&mut game, &[(Space::ReedBank, 5), (Space::Forest, 4)]);

        game.apply_with_plans(
            Action {
                space: Space::ReedBank,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("Reed Bank use succeeds");
        assert_eq!(
            game.public.players[0].supply.get(Good::Reed),
            5,
            "the normal action collects all five reeds"
        );
        assert_eq!(
            game.public
                .accumulations
                .get(&Space::ReedBank)
                .copied()
                .unwrap_or(0),
            0,
            "the just-used space is empty afterwards"
        );
        let pending = game
            .pending
            .clone()
            .expect("Forest still qualifies after the Reed Bank use");
        assert_eq!(
            pending.context.get("type").and_then(|v| v.as_str()),
            Some("after_worker_optional_take_building_resource")
        );
        let candidates = pending.context["candidates"]
            .as_array()
            .expect("candidates");
        let spaces: Vec<&str> = candidates
            .iter()
            .map(|c| c["space"].as_str().expect("space"))
            .collect();
        assert_eq!(spaces, vec!["forest"], "only Forest (4) qualifies");
        assert_eq!(pending.context["default_space"].as_str(), Some("forest"));

        game.resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": true }),
        })
        .expect("confirming the A082 take resolves");

        assert_eq!(game.public.players[0].supply.get(Good::Reed), 5);
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 1);
        assert_eq!(
            game.public.accumulations.get(&Space::Forest).copied(),
            Some(3)
        );
    }

    /// Contract A082-normal-action-drains-space: with only the used Reed Bank
    /// at 5, the collected reeds do not count a second time — no offer.
    #[test]
    fn a082_drained_reed_bank_does_not_qualify() {
        let mut game = game_with_a082_in_hand();
        seat_prerequisite_occupations(&mut game);
        set_accumulations(&mut game, &[]);
        seat_a082(&mut game);
        set_accumulations(&mut game, &[(Space::ReedBank, 5)]);

        game.apply_with_plans(
            Action {
                space: Space::ReedBank,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("Reed Bank use succeeds");

        assert_eq!(game.public.players[0].supply.get(Good::Reed), 5);
        assert!(
            !game.has_pending(),
            "the drained space must not offer the take"
        );
    }

    /// The printed take is optional: a decline leaves both the supply and the
    /// accumulation untouched.
    #[test]
    fn a082_decline_changes_nothing() {
        let mut game = game_with_a082_in_hand();
        seat_prerequisite_occupations(&mut game);
        set_accumulations(&mut game, &[]);
        seat_a082(&mut game);
        set_accumulations(&mut game, &[(Space::Forest, 4)]);

        game.apply_with_plans(
            Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("Day Laborer succeeds");
        assert!(game.has_pending());

        game.resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": false }),
        })
        .expect("declining the A082 take resolves");

        assert_eq!(game.public.players[0].supply.get(Good::Wood), 0);
        assert_eq!(
            game.public.accumulations.get(&Space::Forest).copied(),
            Some(4),
            "the pile stays untouched on a decline"
        );
        assert!(!game.has_pending());
    }

    /// The one-shot headless path (game.apply) accepts the free take with the
    /// deterministic default choice: the fullest qualifying pile, taking its
    /// native resource (ClayPit at 5 beats Forest at 3).
    #[test]
    fn a082_headless_apply_takes_the_default_pile() {
        let mut game = game_with_a082_in_hand();
        seat_prerequisite_occupations(&mut game);
        set_accumulations(&mut game, &[]);
        seat_a082(&mut game);
        set_accumulations(&mut game, &[(Space::Forest, 3), (Space::ClayPit, 5)]);

        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("one-shot apply resolves the free take automatically");

        assert!(
            !game.has_pending(),
            "the headless default must drain the decision"
        );
        assert_eq!(game.public.players[0].supply.get(Good::Clay), 1);
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 0);
        assert_eq!(
            game.public.accumulations.get(&Space::ClayPit).copied(),
            Some(4)
        );
        assert_eq!(
            game.public.accumulations.get(&Space::Forest).copied(),
            Some(3)
        );
    }

    /// The play action itself is an action-space use (「使うたびに」): with a
    /// qualifying pile standing, playing A082 already offers the take.
    #[test]
    fn a082_the_play_action_itself_offers_the_take() {
        let mut game = game_with_a082_in_hand();
        seat_prerequisite_occupations(&mut game);
        set_accumulations(&mut game, &[(Space::Forest, 4)]);

        game.apply_with_plans(play_a082(), None, None, &SimpleHarvestDetails)
            .expect("playing A082 succeeds");
        let pending = game
            .pending
            .clone()
            .expect("the MeetingPlace play itself is an action-space use");
        assert_eq!(
            pending.context.get("type").and_then(|v| v.as_str()),
            Some("after_worker_optional_take_building_resource")
        );

        game.resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": true }),
        })
        .expect("confirming resolves");

        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == CARD));
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 1);
        assert_eq!(
            game.public.accumulations.get(&Space::Forest).copied(),
            Some(3)
        );
    }
}
