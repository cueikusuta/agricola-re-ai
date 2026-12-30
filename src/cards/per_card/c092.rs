// C092 秋の母 (Autumn Mother) - per-card definition (Issue #3450).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};

/// Returns the CardDefinition for C092 秋の母 (Autumn Mother).
///
/// Occupation, no individual cost, no prerequisite, no printed points
/// (ledger `data/bga-card-base-ledger.csv` row C092, the source of truth).
/// Printed effect (ledger `card_text`, the authoritative source for this
/// task): 「収穫の前、家の部屋が空いている場合、すぐに食料3を払うことで、
/// 「家族を増やす」アクションを行うことができる。」
///
/// The effect rides the returning-home AfterReturningHome machinery at each
/// harvest's start: the dedicated tail variant
/// `CardEffect::HarvestStartOptionalFamilyGrowth` is collected by
/// `returning_home::harvest_start_optional_family_growth_effects` into
/// `ReturningHomeOp::OptionalPayment { cost: food 3, extra_action:
/// Some(ExtraHomeAction::FamilyGrowth { requires_room: true }) }` (once per
/// harvest), restricted to `HARVEST_ROUNDS` like the D097 free-play offer.
/// An owner without an empty room is never scheduled, and the queue skips an
/// offer the owner cannot afford, so neither pauses the round (spec case
/// `C092-no-empty-room`). Acceptance pays the 3 food and grows the family
/// through the shared `apply_extra_action`, which also marks the newborn so
/// the harvest's feeding phase charges its 1 food; the one-shot headless
/// path declines the printed 「ことができる」 may (the D010/A029 precedent),
/// so simulations never spend food without a decision.
///
/// Registration: build.rs auto-collects this file into
/// `all_per_card_definitions()`, which the band-C chain
/// (`verified_band_c_cards()`) appends, so C092 reaches the default
/// registry for 2-4 players (eligible at all counts in the spec).
///
/// Spec: data/bga-card-specs/C092.json, test contract:
/// data/bga-card-tests/C092.json.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C092".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::HarvestStartOptionalFamilyGrowth { food_cost: 3 }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_basic_card_set, CardEffect,
        CardKind, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Space, Tile};
    use crate::pending::{PendingResolution, Transition};
    use crate::returning_home::{
        execute_returning_home_queue, harvest_start_optional_family_growth_effects,
        is_c092_family_growth_offer, ExtraHomeAction, ReturningHomeOp, ReturningHomeResolution,
        ReturningHomeStage,
    };
    use std::collections::BTreeMap;

    const CARD: &str = "C092";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C092.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C092.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn c092_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, "C092");
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "no individual cost");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::HarvestStartOptionalFamilyGrowth { food_cost: 3 }]
        );
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set.definition(CARD).expect("C092 joins the game card set");
            assert_eq!(card.kind, CardKind::Occupation);
            assert!(card.cost.is_empty(), "no individual cost");
            assert_eq!(card.points, 0);
            assert_eq!(card.effects, definition.effects);
        }
    }

    #[test]
    fn c092_is_collected_and_reaches_the_game_card_sets() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == "C092")
                .count(),
            1,
            "build.rs must collect C092 exactly once"
        );
        // C-deck cards stay out of the basic two-player preset (c087
        // precedent) and join the game pools through the band-C chain.
        let preset = verified_basic_card_set(2).expect("two-player base set");
        assert!(preset.definition(CARD).is_none());
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            set.definition(CARD)
                .unwrap_or_else(|| panic!("C092 must join the {players}-player pool"));
        }
        assert!(
            crate::registry::build_default_registry()
                .expect("default registry builds")
                .get_by_external(CARD)
                .is_some(),
            "the default registry must register C092"
        );
    }

    #[test]
    fn c092_spec_and_contract_describe_the_harvest_growth() {
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C092 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "秋の母");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "harvest_start");
        assert_eq!(effect["conditions"][0]["predicate"], "has_empty_room");
        assert_eq!(effect["steps"][0]["operation"], "spend_resource");
        assert_eq!(
            effect["steps"][0]["params"],
            serde_json::json!({ "good": "food", "amount": 3 })
        );
        assert_eq!(effect["steps"][1]["operation"], "grant_action");
        assert_eq!(
            effect["steps"][1]["params"],
            serde_json::json!({ "action": "family_growth" })
        );
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "every_harvest");
        assert_eq!(effect["decision_owner"], "owner");

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("C092 contract");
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
        assert_eq!(contract, vec!["C092-harvest-family-growth", "C092-no-empty-room"]);

        let normal = &tests["cases"][0];
        assert_eq!(normal["setup"]["empty_rooms"], 1);
        assert_eq!(normal["setup"]["people"], 2);
        assert_eq!(normal["setup"]["food"], 3);
        assert_eq!(normal["expected"]["food_delta"], -3);
        assert_eq!(normal["expected"]["family_growth_granted"], true);
        let not_triggered = &tests["cases"][1];
        assert_eq!(not_triggered["setup"]["empty_rooms"], 0);
        assert_eq!(not_triggered["expected"]["food_delta"], 0);
        assert_eq!(not_triggered["expected"]["family_growth_granted"], false);
    }

    // ---------------- scheduling ----------------

    /// Two-player game where seat 0 owns a played C092 and holds `food`
    /// food. The starting farm has 2 rooms and 2 family members;
    /// `extra_room` adds a third room so a room stands empty. The deal pool
    /// keeps its untouched composition: C092 is removed from the dealt
    /// hands/undealt piles before the fixture pins ownership.
    fn game_with_c092(extra_room: bool, food: u32) -> Game {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let config = Config {
            players: 2,
            seed: 92,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != "C092");
        }
        game.cards.undealt.retain(|id| id != "C092");
        game.public.players[0].played_cards.push("C092".to_owned());
        if extra_room {
            game.public.players[0].farm[1].tile = Tile::Room;
        }
        game.public.players[0].supply.set(Good::Food, food);
        game.public.active_player = 0;
        game
    }

    #[test]
    fn c092_schedules_a_food_payment_only_during_harvest_rounds() {
        // Non-harvest rounds schedule nothing, even with an empty room.
        let game = game_with_c092(true, 3);
        assert_eq!(game.public.round, 1);
        assert_eq!(game.public.players[0].rooms(), 3);
        assert_eq!(game.public.players[0].family, 2);
        assert!(
            harvest_start_optional_family_growth_effects(&game).is_empty(),
            "round 1 is not a harvest round"
        );

        // C092-harvest-family-growth: round 4, one empty room -> one offer.
        let mut game = game_with_c092(true, 3);
        game.public.round = 4;
        let effects = harvest_start_optional_family_growth_effects(&game);
        assert_eq!(effects.len(), 1, "one played copy schedules one entry");
        let effect = &effects[0];
        assert_eq!(effect.stage, ReturningHomeStage::AfterReturningHome);
        assert_eq!(effect.owner, 0);
        assert_eq!(effect.card_id, "C092");
        assert_eq!(effect.max_per_round, Some(1));
        assert!(effect.worker_index.is_none());
        match &effect.op {
            ReturningHomeOp::OptionalPayment {
                cost,
                gain_goods,
                gain_points,
                grant_to_others,
                extra_action,
                workerless_space,
            } => {
                assert_eq!(cost, &BTreeMap::from([(Good::Food, 3)]));
                assert!(gain_goods.is_empty());
                assert_eq!(*gain_points, 0);
                assert!(grant_to_others.is_none());
                assert_eq!(
                    extra_action.as_ref(),
                    Some(&ExtraHomeAction::FamilyGrowth {
                        requires_room: true
                    })
                );
                assert!(workerless_space.is_none());
            }
            other => panic!("unexpected scheduled op: {other:?}"),
        }

        // C092-no-empty-room: the scheduler itself stays silent about room
        // capacity — the executor skips the offer while the house is full
        // (returning_home's OptionalPayment gate, covered end-to-end by
        // c092_without_an_empty_room_never_pauses).
        let mut game = game_with_c092(false, 3);
        game.public.round = 4;
        assert_eq!(game.public.players[0].rooms(), 2);
        assert_eq!(harvest_start_optional_family_growth_effects(&game).len(), 1);

        // Affordability is judged at execution time: an empty room with no
        // food still schedules, but the queue skips it without pausing.
        let mut game = game_with_c092(true, 0);
        game.public.round = 4;
        assert_eq!(harvest_start_optional_family_growth_effects(&game).len(), 1);
    }

    /// An unaffordable payment never pauses the AfterReturningHome queue:
    /// the offer is skipped and the stage completes without a decision (the
    /// D010-without-food shape, driven directly on the food-less fixture).
    #[test]
    fn c092_without_food_never_pauses() {
        let mut game = game_with_c092(true, 0);
        game.public.round = 4;
        assert_eq!(game.public.players[0].rooms(), 3);
        let effects = harvest_start_optional_family_growth_effects(&game);
        assert_eq!(effects.len(), 1, "the empty room schedules the offer");
        let transition = execute_returning_home_queue(
            &mut game,
            ReturningHomeStage::AfterReturningHome,
            effects,
        )
        .expect("an unaffordable payment never pauses the queue");
        assert_eq!(transition, Transition::Completed);
        assert!(game.pending.is_none());
        assert_eq!(game.public.players[0].supply.get(Good::Food), 0);
        assert_eq!(game.public.players[0].family, 2);
    }

    #[test]
    fn c092_at_family_cap_does_not_offer_unpayable_growth_even_with_empty_room() {
        let mut game = game_with_c092(true, 3);
        for cell in [2, 6, 7] {
            game.public.players[0].farm[cell].tile = Tile::Room;
        }
        game.public.players[0].family = 5;
        game.public.round = 4;
        assert_eq!(game.public.players[0].rooms(), 6);
        let effects = harvest_start_optional_family_growth_effects(&game);
        assert_eq!(effects.len(), 1);
        assert_eq!(
            execute_returning_home_queue(
                &mut game,
                ReturningHomeStage::AfterReturningHome,
                effects,
            )
            .unwrap(),
            Transition::Completed
        );
        assert!(game.pending.is_none());
        assert_eq!(game.public.players[0].family, 5);
        assert_eq!(game.public.players[0].supply.get(Good::Food), 3);
    }

    // ---------------- contract behaviour (real engine flow) ----------------

    /// Seat-aware neutral filler that never touches the Lessons spaces, so
    /// the tests keep full control over occupation plays. `headless` uses
    /// `Game::apply` (no decision channel) instead of the answering apply.
    fn fill_one(game: &mut Game, headless: bool) {
        let seat = game.public.active_player;
        let legal = game.legal_spaces();
        let preferred: &[Space] = if seat == 0 {
            &[Space::DayLaborer, Space::Fishing, Space::GrainSeeds]
        } else {
            &[
                Space::ClayPit,
                Space::ReedBank,
                Space::DayLaborer,
                Space::Fishing,
                Space::GrainSeeds,
            ]
        };
        let space = preferred
            .iter()
            .copied()
            .find(|space| legal.contains(space))
            .expect("neutral filler space");
        let action = Action {
            space,
            detail: Detail::None,
        };
        if headless {
            game.apply(action)
                .unwrap_or_else(|err| panic!("{space:?}: {err}"));
        } else {
            game.apply_with_decisions(action)
                .unwrap_or_else(|err| panic!("{space:?}: {err}"));
        }
    }

    /// Places workers until a decision pauses the game (`true`) or the
    /// round advances past `target_round` without one (`false`). The last
    /// placement of a round runs the returning-home stages, so a harvest-
    /// round offer surfaces while `round` still shows the harvest round.
    fn fill_until(game: &mut Game, target_round: u8, headless: bool) -> bool {
        let mut moves = 0;
        while game.public.round <= target_round {
            if game.has_pending() {
                return true;
            }
            moves += 1;
            assert!(moves < 400, "filler loop did not converge");
            fill_one(game, headless);
        }
        false
    }

    fn accept() -> PendingResolution {
        PendingResolution::Custom {
            payload: serde_json::to_value(ReturningHomeResolution::Accept).unwrap(),
        }
    }

    fn decline() -> PendingResolution {
        PendingResolution::Custom {
            payload: serde_json::to_value(ReturningHomeResolution::Decline).unwrap(),
        }
    }

    /// Reaches the round-4 C092 offer with an empty room. The owner lives
    /// off the Day-Laborer and Fishing fills, so the harvest feeding never
    /// takes a begging marker and the food assertions below stay exact
    /// without out-of-band supply edits mid-flow.
    fn at_first_harvest_offer() -> Game {
        let mut game = game_with_c092(true, 6);
        assert!(
            fill_until(&mut game, 4, false),
            "round 4 (the first harvest) must pause at the C092 offer"
        );
        let pending = game.pending().expect("the C092 offer is stored");
        assert!(is_c092_family_growth_offer(pending));
        assert_eq!(pending.player, 0);
        game
    }

    /// C092-harvest-family-growth through the real flow: accepting pays 3
    /// food, grows the family by one, and the newborn the growth marks eats
    /// 1 food in this harvest's feeding phase (2 adults x 2 + 1 newborn).
    #[test]
    fn c092_accept_pays_three_food_and_grows_the_family() {
        let mut game = at_first_harvest_offer();
        let food_at_offer = game.public.players[0].supply.get(Good::Food);
        let family_before = game.public.players[0].family;

        let step = game
            .resolve_pending_and_resume(accept())
            .expect("the accepted payment resumes and finishes the harvest");
        assert_eq!(step, Transition::Completed);
        assert_eq!(game.public.round, 5, "the harvest ran after the offer");
        assert_eq!(game.public.players[0].family, family_before + 1);
        assert_eq!(
            game.public.players[0].newborns, 0,
            "the newborn fed in this harvest and was reset"
        );
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_at_offer - 3 - 5,
            "3 food for the payment plus 5 food feeding (2 adults + newborn)"
        );
        assert_eq!(game.public.players[0].begging, 0);
        assert!(game.pending.is_none());
    }

    /// C092-declined: declining keeps the food and the family size; the
    /// harvest still runs and feeds the unchanged family.
    #[test]
    fn c092_decline_keeps_the_food_and_family_size() {
        let mut game = at_first_harvest_offer();
        let food_at_offer = game.public.players[0].supply.get(Good::Food);
        let family_before = game.public.players[0].family;

        game.resolve_pending_and_resume(decline())
            .expect("the declined payment resumes and finishes the harvest");
        assert_eq!(game.public.round, 5, "the harvest ran anyway");
        assert_eq!(game.public.players[0].family, family_before);
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_at_offer - 4,
            "only the unchanged family's feeding (2 adults) moved food"
        );
        assert_eq!(game.public.players[0].begging, 0);
        assert!(game.pending.is_none());
    }

    /// C092-no-empty-room through the real flow: with as many rooms as
    /// family members nothing is offered and the harvest completes without
    /// a decision.
    #[test]
    fn c092_without_an_empty_room_never_pauses() {
        let mut game = game_with_c092(false, 3);
        assert_eq!(game.public.players[0].rooms(), 2);
        assert_eq!(game.public.players[0].family, 2);
        assert!(
            !fill_until(&mut game, 4, false),
            "no empty room means no offer at the harvest boundary"
        );
        assert!(!game.has_pending());
        assert_eq!(game.public.round, 5);
        assert_eq!(game.public.players[0].family, 2);
    }

    /// The one-shot headless path resolves the pause with the stored decline
    /// default: `apply` never surfaces the decision and never spends the
    /// 3 food (the D010 "never spend without a decision" precedent).
    #[test]
    fn c092_headless_one_shot_declines_the_payment() {
        let mut game = game_with_c092(true, 3);
        assert!(
            !fill_until(&mut game, 4, true),
            "the headless path never offers"
        );
        assert!(!game.has_pending(), "the headless path never offers");
        assert_eq!(game.public.round, 5);
        assert_eq!(game.public.players[0].family, 2);
        assert_eq!(game.public.players[0].begging, 0);
    }

    /// The offer reopens at every harvest: declined in round 4, closed
    /// through rounds 5-6, offered again in round 7 (spec frequency
    /// `every_harvest`), and the once-per-harvest cap keeps a second same-
    /// round offer from appearing after acceptance.
    #[test]
    fn c092_offer_reopens_at_every_harvest_once_per_harvest() {
        let mut game = at_first_harvest_offer();
        game.resolve_pending_and_resume(accept())
            .expect("accept the round-4 offer");
        // The round-4 accept filled the fixture's only extra room (family 3
        // = rooms 3), and the returning-home executor skips the offer while
        // the house is full. Build one more room during the closed rounds so
        // the round-7 offer has an empty room to grow into.
        game.public.players[0].farm[6].tile = Tile::Room;
        assert_eq!(game.public.players[0].rooms(), 4);
        // Rounds 5 and 6 are not harvest rounds: the offer must stay closed.
        assert!(
            !fill_until(&mut game, 6, false),
            "no offer outside harvest rounds"
        );
        assert!(!game.has_pending(), "round 6 is not a harvest round");
        // Round 7 is the next harvest: the offer returns.
        assert!(
            fill_until(&mut game, 7, false),
            "the next harvest offers the family growth again"
        );
        let pending = game.pending().expect("the round-7 offer");
        assert!(is_c092_family_growth_offer(pending));
        assert_eq!(pending.player, 0);
        game.resolve_pending_and_resume(accept())
            .expect("accept the round-7 offer");
        assert_eq!(game.public.round, 8);
        assert_eq!(game.public.players[0].family, 4);
    }

    /// Registration projection: the C092 effect never fires while playing
    /// the card — the on-play projection applies nothing (mirrors the D097
    /// projection contract).
    #[test]
    fn c092_on_play_projection_applies_nothing() {
        let set = card_set_for_game(2, true);
        let mut player = crate::model::Player::new(0, 0);
        player.supply.set(Good::Food, 3);
        crate::cards::apply_on_play_effects_at_round(&set, &mut player, CARD, Some(1))
            .expect("on-play projection");
        assert_eq!(player.supply.get(Good::Food), 3);
        assert_eq!(player.family, 2);
        assert_eq!(player.begging, 0);
    }
}
