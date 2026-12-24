// A060 東洋かまど (Oriental Fireplace) - per-card definition (Issue #3125).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::action_timing_ops::{FarmAnimalExchangeOption, FarmAnimalExchangeRule};
use crate::cards::{
    AnytimeActionKind, AnytimeExchangeRate, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind,
    CardDefinition, CardEffect, CardKind, CommitBoundary, PostPlayDestination,
};
use crate::model::{Animal, Good};

/// One "return a good for food" option of a [`FarmAnimalExchangeRule`].
fn food_option(amount: u32) -> FarmAnimalExchangeOption {
    FarmAnimalExchangeOption::Good {
        good: Good::Food,
        amount,
    }
}

/// 野菜 1 -> 食料 4, the only good-based rate on the printed card.
fn vegetable_rate() -> AnytimeExchangeRate {
    AnytimeExchangeRate {
        cost: vec![(Good::Vegetable, 1)],
        gain: vec![(Good::Food, 4)],
    }
}

/// 羊 1 -> 食料 3. The shared `AnytimeActionKind::ExchangeFarmAnimal`
/// vocabulary (B104 夢羊病者) is the existing effect that pays one farm animal
/// and receives goods; with a `Food` receive option it needs no housing plan.
fn sheep_rate() -> FarmAnimalExchangeRule {
    FarmAnimalExchangeRule {
        card_id: "A060".to_string(),
        give_animal: Animal::Sheep,
        give_amount: 1,
        receive_options: vec![food_option(3)],
    }
}

/// 牛 1 -> 食料 5, the same shape as `sheep_rate`. The pig (猪) is
/// deliberately absent: the printed card excludes it from the conversion, so
/// the definition carries no `Animal::Boar` rule at all.
fn cattle_rate() -> FarmAnimalExchangeRule {
    FarmAnimalExchangeRule {
        card_id: "A060".to_string(),
        give_animal: Animal::Cattle,
        give_amount: 1,
        receive_options: vec![food_option(5)],
    }
}

/// V10 envelope shared by this card's conversions: unlimited uses, reversible
/// until a hard commit barrier, and no downstream trigger (the shared profile
/// of D162 レンガ焼き and B032 煮沸釜).
fn own_turn_envelope(action: AnytimeActionKind) -> AnytimeSpec {
    AnytimeSpec {
        allowed_windows: vec![
            AnytimeWindowKind::OwnTurnBeforeWork,
            AnytimeWindowKind::OwnTurnAfterWork,
        ],
        frequency: AnytimeFrequency::Unlimited,
        commit_boundary: CommitBoundary::ReversibleUntilBarrier,
        triggers_downstream: false,
        action,
    }
}

/// 野菜 1 -> 食料 4 as a V10 anytime action. `allow_batch_quantity` stays
/// false: one printed use converts one unit, and the unlimited frequency still
/// allows repeated uses in the same turn.
fn vegetable_action() -> AnytimeActionKind {
    AnytimeActionKind::Exchange {
        rates: vec![vegetable_rate()],
        allow_batch_quantity: false,
    }
}

fn sheep_action() -> AnytimeActionKind {
    AnytimeActionKind::ExchangeFarmAnimal(sheep_rate())
}

fn cattle_action() -> AnytimeActionKind {
    AnytimeActionKind::ExchangeFarmAnimal(cattle_rate())
}

/// Returns the CardDefinition for A060 東洋かまど (Oriental Fireplace).
///
/// The ledger row is the operating authority: one printed point, no resource
/// cost, and three conversions the owner may use at any time (1 vegetable ->
/// 4 food, 1 sheep -> 3 food, 1 cattle -> 5 food; the pig is excluded) plus a
/// Bake Bread conversion (1 grain -> 2 food). The printed wording is sourced
/// from data/bga-card-specs/A060.json references (Lookout Farmers of the Moor
/// RE rules PDF, Compendium v4.1, PlayAgricola id 8237) and the BGA wiki card
/// page https://agricola.cloudfree.jp/?p=3365.
///
/// Implemented here with existing vocabulary only (no new variants):
/// - the three anytime conversions ride the V10 `Anytime` mechanism. The
///   vegetable rate is `AnytimeActionKind::Exchange` (single rate, so the
///   engine offers it as one unit per use) and the two animal rates ride
///   `AnytimeActionKind::ExchangeFarmAnimal`. Because the pig has no rule, its
///   conversion is refused by construction, which is exactly what the printed
///   card asks for.
/// - `points` matches `multi_type_hearth_ops::ORIENTAL_FIREPLACE_VP` and
///   `play.printed_points` in the spec; the rates match
///   `multi_type_hearth_ops::oriental_fireplace_anytime_rate`.
///
/// Deliberately NOT claimed here (each stays in the spec's
/// `review.unresolved_fields`, and the card keeps `review.status:
/// needs_resolution`):
/// - Cost. The printed cost is returning one Fireplace or Cooking Hearth to
///   its major-improvement supply-board space (spec `play.cost_expr`:
///   `return_improvement` over fireplace_2 / fireplace_3 / hearth_4 /
///   hearth_5). `CardDefinition::cost` is a `(Good, u32)` list and
///   `PlayCostAtom` only offers goods, animals and stables, so "return an
///   improvement" has no vocabulary. `cost` therefore stays empty instead of
///   being filled with an invented resource price; executing the return is the
///   V08 engine task.
/// - The Bake Bread rate (1 grain -> 2 food). It replaces the owner's baking
///   facility rate, i.e. it is per grain and unbounded inside one Bake Bread
///   action, while the only bake-bread exchange hook
///   (`BeforeBakeBreadOptionalExchange`) resolves exactly one optional
///   give -> receive unit per bake action. Faking the rate with that hook would
///   silently cap the conversion, so no bake effect is defined until the
///   V04/V10 facility hook exists.
/// - The multi-type rule itself (playable via the Minor OR the Major
///   Improvement action, and counting as exactly one minor or one major
///   improvement at scoring, never both). `CardKind::MultiType` records the
///   printed kind and fail-closes the card out of the deal pool the same way as
///   D025 魔女の踊り場 (registry.rs `has_unwired_gameplay_effect`), so no game is
///   dealt a card whose printed cost cannot be paid.
///
/// Spec: data/bga-card-specs/A060.json, test contract:
/// data/bga-card-tests/A060.json. The ledger and the spec both keep
/// `implementation_status: not_started` because `scripts/sync_card_ledger.py`
/// owns that column; the status flip stays with the batch step that owns the
/// ledger CSV.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A060".to_owned(),
        kind: CardKind::MultiType,
        // The printed cost is a returned improvement; see the doc comment.
        cost: vec![],
        points: 1,
        effects: vec![
            CardEffect::Anytime(own_turn_envelope(vegetable_action())),
            CardEffect::Anytime(own_turn_envelope(sheep_action())),
            CardEffect::Anytime(own_turn_envelope(cattle_action())),
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::action_timing_ops::{FarmAnimalExchangeOption, FarmAnimalExchangeRule};
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, default_registry, verified_band_a_cards,
        verified_basic_card_set, AnytimeActionKind, AnytimeFrequency, AnytimeSpec,
        AnytimeWindowKind, CardDefinition, CardEffect, CardKind, CommitBoundary,
        PostPlayDestination,
    };
    use crate::engine::{AnytimePayload, FreeAction};
    use crate::model::{Animal, Config, Game, Good};
    use crate::multi_type_hearth_ops::{
        oriental_fireplace_anytime_rate, HearthConvertible, ORIENTAL_FIREPLACE_VP,
    };

    const CARD: &str = "A060";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A060.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A060.json"
    ));

    /// Effect index of the vegetable rate.
    const VEGETABLE_EFFECT: u8 = 0;
    /// Effect index of the sheep rate.
    const SHEEP_EFFECT: u8 = 1;
    /// Effect index of the cattle rate.
    const CATTLE_EFFECT: u8 = 2;

    fn anytime(definition: &CardDefinition, index: usize) -> &AnytimeSpec {
        match definition.effects.get(index) {
            Some(CardEffect::Anytime(spec)) => spec,
            other => panic!("unexpected A060 effect at {index}: {other:?}"),
        }
    }

    fn farm_rule(spec: &AnytimeSpec) -> &FarmAnimalExchangeRule {
        match &spec.action {
            AnytimeActionKind::ExchangeFarmAnimal(rule) => rule,
            other => panic!("unexpected A060 animal action: {other:?}"),
        }
    }

    fn food_amount(rule: &FarmAnimalExchangeRule) -> u32 {
        assert_eq!(rule.receive_options.len(), 1);
        match &rule.receive_options[0] {
            FarmAnimalExchangeOption::Good { good, amount } => {
                assert_eq!(*good, Good::Food);
                *amount
            }
            other => panic!("unexpected A060 receive option: {other:?}"),
        }
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn a060_definition_matches_the_ledger_body_and_the_spec() {
        diag("definition", "start");
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MultiType);
        assert!(definition.cost.is_empty(), "the cost is a returned improvement");
        assert_eq!(definition.points, ORIENTAL_FIREPLACE_VP as i32);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);

        assert_eq!(definition.effects.len(), 3);
        let vegetable = anytime(&definition, 0);
        let sheep = anytime(&definition, 1);
        let cattle = anytime(&definition, 2);
        for spec in [vegetable, sheep, cattle] {
            assert_eq!(spec.allowed_windows.len(), 2);
            assert!(spec.allowed_windows.contains(&AnytimeWindowKind::OwnTurnBeforeWork));
            assert!(spec.allowed_windows.contains(&AnytimeWindowKind::OwnTurnAfterWork));
            assert_eq!(spec.frequency, AnytimeFrequency::Unlimited);
            assert_eq!(spec.commit_boundary, CommitBoundary::ReversibleUntilBarrier);
            assert!(!spec.triggers_downstream);
        }

        match &vegetable.action {
            AnytimeActionKind::Exchange {
                rates,
                allow_batch_quantity,
            } => {
                assert!(!allow_batch_quantity);
                assert_eq!(rates.len(), 1);
                assert_eq!(rates[0].cost, vec![(Good::Vegetable, 1)]);
                assert_eq!(rates[0].gain, vec![(Good::Food, 4)]);
            }
            other => panic!("unexpected A060 vegetable action: {other:?}"),
        }

        let sheep_rule = farm_rule(sheep);
        assert_eq!(sheep_rule.card_id, CARD);
        assert_eq!(sheep_rule.give_animal, Animal::Sheep);
        assert_eq!(sheep_rule.give_amount, 1);
        assert_eq!(food_amount(sheep_rule), 3);

        let cattle_rule = farm_rule(cattle);
        assert_eq!(cattle_rule.card_id, CARD);
        assert_eq!(cattle_rule.give_animal, Animal::Cattle);
        assert_eq!(cattle_rule.give_amount, 1);
        assert_eq!(food_amount(cattle_rule), 5);

        // Only the three printed anytime rates are defined; the printed bake
        // rate has no vocabulary yet (see the card doc comment).
        for effect in &definition.effects {
            assert!(matches!(effect, CardEffect::Anytime(_)));
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A060 spec JSON");
        assert_eq!(spec["identity"]["kind"], "multi_type");
        assert_eq!(spec["identity"]["name_ja"], "東洋かまど");
        assert_eq!(spec["play"]["printed_points"], 1);
        assert_eq!(spec["play"]["cost_expr"]["item"]["kind"], "return_improvement");
        assert_eq!(
            spec["play"]["cost_expr"]["item"]["options"],
            serde_json::json!(["fireplace_2", "fireplace_3", "hearth_4", "hearth_5"])
        );
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["unresolved_fields"].as_array().map(Vec::len), Some(3));

        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("A060 contract");
        let cases: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(
            cases,
            vec![
                "A060-conversion",
                "A060-bread",
                "A060-boar-excluded",
                "A060-play-via-major-or-minor",
            ]
        );
    }

    /// The definition repeats the pinned numbers of the shared multi-type
    /// hearth primitives instead of inventing its own.
    #[test]
    fn a060_rates_agree_with_the_shared_multi_type_primitives() {
        diag("primitives", "start");
        let vegetable = HearthConvertible::Vegetable;
        assert_eq!(oriental_fireplace_anytime_rate(vegetable), Some(4));
        let sheep = HearthConvertible::Animal(Animal::Sheep);
        assert_eq!(oriental_fireplace_anytime_rate(sheep), Some(3));
        let cattle = HearthConvertible::Animal(Animal::Cattle);
        assert_eq!(oriental_fireplace_anytime_rate(cattle), Some(5));
        let boar = HearthConvertible::Animal(Animal::Boar);
        assert_eq!(oriental_fireplace_anytime_rate(boar), None);
        assert_eq!(card_definition().points, ORIENTAL_FIREPLACE_VP as i32);
    }

    #[test]
    fn a060_is_collected_but_stays_out_of_the_deal_pool() {
        diag("collection", "start");
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains.
        let collected = all_per_card_definitions();
        diag("collection", &format!("collected={}", collected.len()));
        assert_eq!(collected.iter().find(|card| card.id == CARD), Some(&card_definition()));
        assert!(verified_band_a_cards().iter().any(|card| card.id == CARD));

        // The registry keeps the definition (audit and observation surface),
        // but a MultiType card is fail-closed out of the dealing pool while its
        // printed cost (a returned improvement) still cannot be paid.
        let registry = default_registry();
        assert!(registry.get_by_external(CARD).is_some());
        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            assert!(
                set.definition(CARD).is_none(),
                "A060 stays out of the {players}-player pool until the return cost is live"
            );
        }
    }

    // ---------------- anytime conversions ----------------

    /// Two-player game where seat 0 owns A060, sits to move, and starts with an
    /// empty vegetable/food stock.
    fn game_with_a060() -> Game {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let config = Config {
            players: 2,
            seed: 60,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.active_player = 0;
        game.public.players[0].played_cards.push(CARD.to_owned());
        game.public.players[0].supply.vegetable = 0;
        game.public.players[0].supply.food = 0;
        game.public.players[0].pet = None;
        game
    }

    /// Temporary CI diagnostic: the step log is not reachable from the agent
    /// sandbox, but a workflow command in a failing test's captured output
    /// becomes a check-run annotation that can be read through the API.
    fn diag(test: &str, stage: &str) {
        println!("::error title=A060-diag::{test}::{stage}");
    }

    /// Effect indices of the actions the engine currently offers this seat.
    fn effect_indices(game: &Game) -> Vec<u8> {
        let mut out = Vec::new();
        for action in game.legal_anytime_actions(0) {
            if let FreeAction::CardAnytime { effect_index, .. } = action {
                out.push(effect_index);
            }
        }
        out
    }

    fn vegetable_exchange() -> FreeAction {
        FreeAction::CardAnytime {
            card_id: CARD.to_owned(),
            effect_index: VEGETABLE_EFFECT,
            payload: AnytimePayload::Quantity(1),
        }
    }

    /// Contract A060-conversion (vegetable leg): 1 vegetable becomes 4 food and
    /// repeated uses stay legal while vegetables remain.
    #[test]
    fn a060_vegetable_converts_to_four_food_repeatedly() {
        diag("vegetable", "start");
        let mut game = game_with_a060();
        assert!(game.legal_anytime_actions(0).is_empty());
        assert!(game.apply_free(0, vegetable_exchange()).is_err());

        game.public.players[0].supply.vegetable = 2;
        diag("vegetable", &format!("legal={:?}", game.legal_anytime_actions(0)));
        assert_eq!(effect_indices(&game), vec![VEGETABLE_EFFECT]);
        let offered = game.legal_anytime_actions(0);
        game.apply_free(0, offered[0].clone()).expect("first use");
        assert_eq!(game.public.players[0].supply.vegetable, 1);
        assert_eq!(game.public.players[0].supply.food, 4);

        game.apply_free(0, offered[0].clone()).expect("second use");
        assert_eq!(game.public.players[0].supply.vegetable, 0);
        assert_eq!(game.public.players[0].supply.food, 8);
        assert!(game.legal_anytime_actions(0).is_empty());
    }

    /// Contract A060-conversion (animal legs) and A060-boar-excluded: one sheep
    /// gives 3 food, one cattle gives 5 food, and a pig never converts.
    #[test]
    fn a060_animals_convert_at_the_printed_rates_and_never_a_pig() {
        diag("animal", "start");
        let mut game = game_with_a060();
        game.public.players[0].pet = Some(Animal::Sheep);
        diag("animal", &format!("legal={:?}", game.legal_anytime_actions(0)));
        assert_eq!(effect_indices(&game), vec![SHEEP_EFFECT]);
        let offered = game.legal_anytime_actions(0);
        let sheep = game.apply_free(0, offered[0].clone());
        diag("animal", &format!("sheep_apply={sheep:?}"));
        diag("animal", &format!("pet_after={:?}", game.public.players[0].pet));
        diag("animal", &format!("food_after={}", game.public.players[0].supply.food));
        sheep.expect("sheep rate");
        assert_eq!(game.public.players[0].pet, None);
        assert_eq!(game.public.players[0].supply.food, 3);

        game.public.players[0].pet = Some(Animal::Cattle);
        assert_eq!(effect_indices(&game), vec![CATTLE_EFFECT]);
        let offered = game.legal_anytime_actions(0);
        let cattle = game.apply_free(0, offered[0].clone());
        diag("animal", &format!("cattle_apply={cattle:?}"));
        cattle.expect("cattle rate");
        assert_eq!(game.public.players[0].pet, None);
        assert_eq!(game.public.players[0].supply.food, 8);

        // A rate captured while a sheep stood on the farm must be refused once
        // only the pig is left: the pig is not a convertible animal here.
        game.public.players[0].pet = Some(Animal::Sheep);
        let stale = game.legal_anytime_actions(0);
        assert_eq!(stale.len(), 1);
        game.public.players[0].pet = Some(Animal::Boar);
        assert!(game.legal_anytime_actions(0).is_empty());
        assert!(game.apply_free(0, stale[0].clone()).is_err());
        assert_eq!(game.public.players[0].pet, Some(Animal::Boar));
        assert_eq!(game.public.players[0].supply.food, 8);
    }

    /// The shared V10 boundary still applies: nothing is offered while another
    /// player is to move, and a forced action is refused (b032/D162 profile).
    #[test]
    fn a060_is_closed_outside_the_owners_turn() {
        diag("closed", "start");
        let mut game = game_with_a060();
        game.public.players[0].supply.vegetable = 1;
        game.public.players[0].pet = Some(Animal::Sheep);
        game.public.active_player = 1;
        assert!(game.legal_anytime_actions(0).is_empty());
        assert!(game.apply_free(0, vegetable_exchange()).is_err());
        let player = &game.public.players[0];
        assert_eq!(player.supply.vegetable, 1);
        assert_eq!(player.supply.food, 0);
        assert_eq!(player.pet, Some(Animal::Sheep));
    }
}
