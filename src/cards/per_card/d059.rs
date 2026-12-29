// D059 掘り土窯 (Earth Oven) - per-card definition (Issue #3443).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed body (source of truth: data/bga-card-base-ledger.csv row D059
// `card_text`): 「いつでも: 野菜1→食料3 猪1→食料3 羊1→食料2 牛1→食料3
// 「パンを焼く」: 小麦1→食料2」. Ledger `prerequisite`: 「かまどを返す」,
// `printed_points`: 3, `kind`: multi_type, `cost`: none.
//
// The ledger row, data/bga-card-specs/D059.json and data/bga-card-tests/D059.json
// agree on the printed numbers, so this file implements exactly those: the four
// anytime conversions (1 vegetable -> 3 food, 1 sheep -> 2 food, 1 boar -> 3
// food, 1 cattle -> 3 food) and the printed 3 victory points. The pig is a
// printed rate here, unlike A060 東洋かまど (see the tests).
//
// Implemented with existing vocabulary only (no new `CardEffect` variants):
// - The vegetable rate rides `AnytimeActionKind::Exchange` (one rate, so one
//   printed use converts one unit; `allow_batch_quantity` stays false).
// - The three animal rates ride `AnytimeActionKind::ExchangeFarmAnimal`, the
//   same B104 夢羊病者 / A060 shape that pays one farm animal and receives
//   goods, so a `Food` receive option needs no housing plan.
// - The prerequisite 「かまどを返す」 is modelled the way D060 大製陶所 models
//   its 「製陶所を返す」: as `CardRequirement::HasImprovementAnyOf` over the two
//   Fireplaces, because a return *cost* has no `CardDefinition::cost` /
//   `PlayCostAtom` representation (`PlayCostAtom` only carries goods, animals
//   and stables). Cooking Hearths are left out of the list, which is the printed
//   restriction (spec `play.cost_expr.item.options` = fireplace_2 /
//   fireplace_3 only).
//
// Deliberately NOT claimed here - each stays in the spec's
// `review.unresolved_fields`, so the card keeps `review.status:
// needs_resolution` and the ledger keeps `implementation_status: in_progress`
// (machine-synced to this partial per-card implementation, whose open parts
// stay recorded in the spec):
// - Executing the return itself is implemented since Issue #3983: the play
//   dispatcher (`src/card_events/dispatch/play.rs`) moves the owned Fireplace
//   back to the supply board once, after the Replace prerequisite saw it, and
//   `registry::deal_kind` deals D059 through its minor card back.
// - The multi-type counting rule is registered in
//   `crate::multi_role_card_ops` (minor or major, one role per check).
// - The Bake Bread rate (1 grain -> 2 food) rides the shared minor baking
//   slot: `CardEffect::Passive { rule: PassiveRule::MinorBakingSlot(
//   MinorBakingSlot::EarthOven) }` (profile: unlimited grain, 2 food per
//   grain, cooking symbol), the same live route E063/E064/A060 use. The
//   ordinary Bake Bread action and the granted on-play bake quote every owned
//   `BakingSource::Minor` alongside the physical major improvements.
//
// Sources for the printed wording and the readings above (details in
// docs/rule-decisions.md and the PR body):
// - data/bga-card-specs/D059.json `bga.references`: Lookout Farmers of the Moor
//   RE rules PDF (official, checked 2026-12-14), Agricola RE Unofficial
//   Compendium v4.1 (unofficial, 2026-12-14) and the BGA wiki card page
//   https://agricola.cloudfree.jp/?p=2862 (unofficial, 2026-11-14).
// - AgricolaDB https://db.agricolajp.dev/AG2/card/D059/ (unofficial, 2024-08-05)
//   prints the same cost 「かまどを返す」, 3 points and the same conversion text.
//
// Spec: data/bga-card-specs/D059.json, test contract:
// data/bga-card-tests/D059.json.

use crate::action_timing_ops::{FarmAnimalExchangeOption, FarmAnimalExchangeRule};
use crate::baking_capability::MinorBakingSlot;
use crate::cards::{
    AnytimeActionKind, AnytimeExchangeRate, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind,
    CardDefinition, CardEffect, CardKind, CardRequirement, CommitBoundary, PassiveRule,
    PostPlayDestination,
};
use crate::model::{Animal, Good, Improvement};

/// One "return a good for food" option of a [`FarmAnimalExchangeRule`].
fn food_option(amount: u32) -> FarmAnimalExchangeOption {
    FarmAnimalExchangeOption::Good {
        good: Good::Food,
        amount,
    }
}

/// 野菜 1 -> 食料 3, the only good-based rate on the printed card.
fn vegetable_rate() -> AnytimeExchangeRate {
    AnytimeExchangeRate {
        cost: vec![(Good::Vegetable, 1)],
        gain: vec![(Good::Food, 3)],
    }
}

/// One printed farm-animal rate: exactly one `animal` becomes `food` food.
/// 羊 1 -> 食料 2, 猪 1 -> 食料 3 and 牛 1 -> 食料 3 all have this shape, so the
/// three rules share one constructor.
fn animal_rate(animal: Animal, food: u32) -> FarmAnimalExchangeRule {
    FarmAnimalExchangeRule {
        card_id: "D059".to_string(),
        give_animal: animal,
        give_amount: 1,
        receive_options: vec![food_option(food)],
    }
}

/// 羊 1 -> 食料 2.
fn sheep_rate() -> FarmAnimalExchangeRule {
    animal_rate(Animal::Sheep, 2)
}

/// 猪 1 -> 食料 3. The pig IS a printed rate here, so the two hearth cards
/// cannot share one animal list (A060 excludes the pig).
fn boar_rate() -> FarmAnimalExchangeRule {
    animal_rate(Animal::Boar, 3)
}

/// 牛 1 -> 食料 3.
fn cattle_rate() -> FarmAnimalExchangeRule {
    animal_rate(Animal::Cattle, 3)
}

/// V10 envelope shared by this card's conversions: unlimited uses, reversible
/// until a hard commit barrier, and no downstream trigger (the same profile as
/// A060, D162 レンガ焼き and B032 煮沸釜).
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

/// 野菜 1 -> 食料 3 as a V10 anytime action. `allow_batch_quantity` stays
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

fn boar_action() -> AnytimeActionKind {
    AnytimeActionKind::ExchangeFarmAnimal(boar_rate())
}

fn cattle_action() -> AnytimeActionKind {
    AnytimeActionKind::ExchangeFarmAnimal(cattle_rate())
}

/// Returns the CardDefinition for D059 掘り土窯 (Earth Oven).
///
/// The ledger row is the operating authority: three printed points, no resource
/// cost, the prerequisite 「かまどを返す」 (return a Fireplace - Fireplace 2 or
/// Fireplace 3, never a Cooking Hearth) and four conversions the owner may use
/// at any time. `points` matches `multi_type_hearth_ops::EARTH_OVEN_VP` and
/// `play.printed_points`; the four rates match
/// `multi_type_hearth_ops::earth_oven_anytime_rate`, and the return restriction
/// matches `multi_type_hearth_ops::can_return_for_earth_oven` and
/// `hard_cluster_7_ops::d059_can_return_improvement`.
///
/// See the file header for what is implemented and which printed parts stay
/// held open (return execution, multi-type counting, Bake Bread rate).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D059".to_owned(),
        kind: CardKind::MultiType,
        // The printed cost is a returned Fireplace; see the file header.
        cost: vec![],
        points: 3,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::HasImprovementAnyOf {
                    improvements: vec![Improvement::Fireplace2, Improvement::Fireplace3],
                },
            },
            CardEffect::Anytime(own_turn_envelope(vegetable_action())),
            CardEffect::Anytime(own_turn_envelope(sheep_action())),
            CardEffect::Anytime(own_turn_envelope(boar_action())),
            CardEffect::Anytime(own_turn_envelope(cattle_action())),
            CardEffect::Passive {
                rule: PassiveRule::MinorBakingSlot(MinorBakingSlot::EarthOven),
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::{card_definition, MinorBakingSlot};
    use crate::action_timing_ops::{FarmAnimalExchangeOption, FarmAnimalExchangeRule};
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, default_registry,
        verified_band_a_cards, verified_basic_card_set, AnytimeActionKind, AnytimeFrequency,
        AnytimeSpec, AnytimeWindowKind, CardDefinition, CardEffect, CardKind, CardSet,
        CommitBoundary, PassiveRule, PostPlayDestination,
    };
    use crate::engine::{Action, AnytimePayload, Detail, FreeAction};
    use crate::model::{Animal, Config, Game, Good, Improvement, Player, Space};
    use crate::multi_type_hearth_ops::{
        can_return_for_earth_oven, earth_oven_anytime_rate, HearthConvertible, ReturnableHearth,
        EARTH_OVEN_VP,
    };

    const CARD: &str = "D059";

    /// The ledger `card_text` of row D059, split so the printed body stays
    /// readable; no piece adds or drops a space.
    const PRINTED_CARD_TEXT: &str = concat!(
        "いつでも: ",
        "野菜1→食料3 ",
        "猪1→食料3 ",
        "羊1→食料2 ",
        "牛1→食料3 ",
        "「パンを焼く」: 小麦1→食料2"
    );

    const LEDGER: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-base-ledger.csv"
    ));
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D059.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D059.json"
    ));

    /// Effect index of the printed 「かまどを返す」 prerequisite.
    const PREREQUISITE_EFFECT: usize = 0;
    /// Effect index of the vegetable rate.
    const VEGETABLE_EFFECT: u8 = 1;
    /// Effect index of the sheep rate.
    const SHEEP_EFFECT: u8 = 2;
    /// Effect index of the boar rate.
    const BOAR_EFFECT: u8 = 3;
    /// Effect index of the cattle rate.
    const CATTLE_EFFECT: u8 = 4;

    /// One field of the D059 ledger row. The row holds exactly one value per
    /// header column and no quoted commas, so a positional split is exact (the
    /// same reading D060's tests use for their row).
    fn ledger_field(field: &str) -> &'static str {
        let mut lines = LEDGER.lines();
        let header = lines.next().expect("ledger header");
        let row = lines.find(|line| line.starts_with("D059,")).expect("D059 ledger row");
        let index = header
            .split(',')
            .position(|name| name == field)
            .unwrap_or_else(|| panic!("ledger column {field}"));
        row.split(',').nth(index).expect("D059 ledger value")
    }

    fn anytime(definition: &CardDefinition, index: usize) -> &AnytimeSpec {
        match definition.effects.get(index) {
            Some(CardEffect::Anytime(spec)) => spec,
            other => panic!("unexpected D059 effect at {index}: {other:?}"),
        }
    }

    fn farm_rule(spec: &AnytimeSpec) -> &FarmAnimalExchangeRule {
        match &spec.action {
            AnytimeActionKind::ExchangeFarmAnimal(rule) => rule,
            other => panic!("unexpected D059 animal action: {other:?}"),
        }
    }

    fn food_amount(rule: &FarmAnimalExchangeRule) -> u32 {
        assert_eq!(rule.receive_options.len(), 1);
        match &rule.receive_options[0] {
            FarmAnimalExchangeOption::Good { good, amount } => {
                assert_eq!(*good, Good::Food);
                *amount
            }
            other => panic!("unexpected D059 receive option: {other:?}"),
        }
    }

    // ---------------- definition / ledger / spec / contract ----------------

    #[test]
    fn d059_definition_matches_the_ledger_card_text_and_the_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MultiType);
        assert!(definition.cost.is_empty(), "the cost is a returned Fireplace");
        assert_eq!(definition.points, 3);
        assert_eq!(definition.points, EARTH_OVEN_VP as i32);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);

        // The ledger row this definition is implemented from.
        assert_eq!(ledger_field("card_id"), CARD);
        assert_eq!(ledger_field("kind"), "multi_type");
        assert_eq!(ledger_field("name_ja"), "掘り土窯");
        assert_eq!(ledger_field("name_en"), "Earth Oven");
        assert_eq!(ledger_field("cost"), "none");
        assert_eq!(ledger_field("prerequisite"), "かまどを返す");
        assert_eq!(ledger_field("printed_points"), "3");
        assert_eq!(ledger_field("card_text"), PRINTED_CARD_TEXT);

        // Prerequisite: a Fireplace of either size, never a Cooking Hearth.
        assert_eq!(definition.effects.len(), 6);
        match &definition.effects[PREREQUISITE_EFFECT] {
            CardEffect::Prerequisite { rule } => {
                let fireplaces = vec![Improvement::Fireplace2, Improvement::Fireplace3];
                let expected = crate::cards::CardRequirement::HasImprovementAnyOf {
                    improvements: fireplaces,
                };
                assert_eq!(rule, &expected);
            }
            other => panic!("unexpected D059 prerequisite effect: {other:?}"),
        }

        for index in 1..=usize::from(CATTLE_EFFECT) {
            let spec = anytime(&definition, index);
            let windows = &spec.allowed_windows;
            assert_eq!(windows.len(), 2);
            assert!(windows.contains(&AnytimeWindowKind::OwnTurnBeforeWork));
            assert!(windows.contains(&AnytimeWindowKind::OwnTurnAfterWork));
            assert_eq!(spec.frequency, AnytimeFrequency::Unlimited);
            assert_eq!(spec.commit_boundary, CommitBoundary::ReversibleUntilBarrier);
            assert!(!spec.triggers_downstream);
        }

        match &anytime(&definition, usize::from(VEGETABLE_EFFECT)).action {
            AnytimeActionKind::Exchange {
                rates,
                allow_batch_quantity,
            } => {
                assert!(!allow_batch_quantity);
                assert_eq!(rates.len(), 1);
                assert_eq!(rates[0].cost, vec![(Good::Vegetable, 1)]);
                assert_eq!(rates[0].gain, vec![(Good::Food, 3)]);
            }
            other => panic!("unexpected D059 vegetable action: {other:?}"),
        }

        let animals = [
            (SHEEP_EFFECT, Animal::Sheep, 2),
            (BOAR_EFFECT, Animal::Boar, 3),
            (CATTLE_EFFECT, Animal::Cattle, 3),
        ];
        for (index, animal, food) in animals {
            let rule = farm_rule(anytime(&definition, usize::from(index)));
            assert_eq!(rule.card_id, CARD);
            assert_eq!(rule.give_animal, animal);
            assert_eq!(rule.give_amount, 1);
            assert_eq!(food_amount(rule), food);
        }

        // The printed 「パンを焼く」 rate is the shared unlimited Earth Oven slot.
        assert_eq!(
            definition.effects[5],
            CardEffect::Passive {
                rule: PassiveRule::MinorBakingSlot(MinorBakingSlot::EarthOven),
            }
        );
        assert_eq!(
            crate::baking_capability::BakingSource::Minor(MinorBakingSlot::EarthOven).profile(),
            Some(crate::baking_capability::BakingProfile {
                max_grain: u32::MAX,
                food_per_grain: 2,
                cooking_symbol: true,
            })
        );

        // The spec and the contract carry the same printed card.
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D059 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "multi_type");
        assert_eq!(spec["identity"]["name_ja"], "掘り土窯");
        assert_eq!(spec["identity"]["name_en"], "Earth Oven");
        assert_eq!(spec["play"]["action"], "special");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(
            spec["play"]["prerequisites"],
            serde_json::json!([{"predicate": "has_improvement", "params": {"kind": "fireplace"}}])
        );
        assert_eq!(spec["play"]["printed_points"], 3);
        assert_eq!(spec["play"]["cost_expr"]["item"]["kind"], "return_improvement");
        assert_eq!(
            spec["play"]["cost_expr"]["item"]["options"],
            serde_json::json!(["fireplace_2", "fireplace_3"])
        );
        assert_eq!(spec["post_play"]["destination"], "played_area");

        let contract: serde_json::Value = serde_json::from_str(CONTRACT).expect("D059 contract");
        let cases: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let expected = ["D059-cost-prereq", "D059-conversion-rates", "D059-bake-bread"];
        assert_eq!(cases, expected);
        let rates = &contract["cases"][1]["action"]["convert_rates_check"];
        assert_eq!(rates["vegetable"], 3);
        assert_eq!(rates["sheep"], 2);
        assert_eq!(rates["boar"], 3);
        assert_eq!(rates["cattle"], 3);
        assert_eq!(contract["cases"][1]["expected"]["rates_match"], serde_json::json!(true));
    }

    /// The definition repeats the pinned numbers of the shared multi-type hearth
    /// primitives and of the D059 return rule instead of inventing its own.
    #[test]
    fn d059_rates_and_return_rules_agree_with_the_shared_primitives() {
        assert_eq!(card_definition().points, EARTH_OVEN_VP as i32);
        assert_eq!(earth_oven_anytime_rate(HearthConvertible::Vegetable), 3);
        assert_eq!(earth_oven_anytime_rate(HearthConvertible::Animal(Animal::Sheep)), 2);
        assert_eq!(earth_oven_anytime_rate(HearthConvertible::Animal(Animal::Boar)), 3);
        assert_eq!(earth_oven_anytime_rate(HearthConvertible::Animal(Animal::Cattle)), 3);

        // Only Fireplaces are returnable for D059; both Cooking Hearths are
        // rejected on the printed card and by both shared helper shapes.
        assert!(can_return_for_earth_oven(ReturnableHearth::Fireplace2));
        assert!(can_return_for_earth_oven(ReturnableHearth::Fireplace3));
        assert!(!can_return_for_earth_oven(ReturnableHearth::CookingHearth4));
        assert!(!can_return_for_earth_oven(ReturnableHearth::CookingHearth5));

        use crate::hard_cluster_7_ops::{d059_can_return_improvement, ReturnedOvenKind};
        assert!(d059_can_return_improvement(ReturnedOvenKind::Fireplace));
        assert!(!d059_can_return_improvement(ReturnedOvenKind::CookingHearth));
    }

    /// The 「かまどを返す」 prerequisite is expressed as ownership of a Fireplace:
    /// a player with either Fireplace may play the card, a player with only a
    /// Cooking Hearth may not, and the return itself is NOT executed (the
    /// Fireplace stays owned until the V08 engine work lands).
    #[test]
    fn d059_prerequisite_needs_a_fireplace_and_never_a_cooking_hearth() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let definition = card_definition();

        for fireplace in [Improvement::Fireplace2, Improvement::Fireplace3] {
            let mut owner = Player::new(0, 0);
            owner.improvements.push(fireplace);
            assert!(
                can_play(&set, &definition, &owner, 1, 0),
                "{fireplace:?} is a printed return cost"
            );
            // The prerequisite only reads ownership: nothing is returned.
            assert_eq!(owner.improvements, vec![fireplace]);
        }

        for hearth in [Improvement::Hearth4, Improvement::Hearth5] {
            let mut owner = Player::new(0, 0);
            owner.improvements.push(hearth);
            assert!(
                !can_play(&set, &definition, &owner, 1, 0),
                "{hearth:?} cannot pay this card's printed return cost"
            );
        }

        let bare = Player::new(0, 0);
        assert!(!can_play(&set, &definition, &bare, 1, 0));
    }

    #[test]
    fn d059_is_collected_and_dealt_through_its_minor_card_back() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains.
        let collected = all_per_card_definitions();
        let defined = collected.iter().find(|card| card.id == CARD).cloned();
        assert_eq!(defined, Some(card_definition()));
        assert!(verified_band_a_cards().iter().any(|card| card.id == CARD));

        // Issue #3983: the Fireplace return is executed by the play dispatcher,
        // so the registry deals D059 through its minor card back while the
        // printed multi-type role stays in the per-card definition.
        let registry = default_registry();
        assert!(registry.get_by_external(CARD).is_some());
        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            let dealt = set.definition(CARD).expect("D059 is dealt");
            assert_eq!(dealt.kind, CardKind::MinorImprovement);
        }
    }

    // ---------------- anytime conversions ----------------

    /// Two-player game where seat 0 owns D059, sits to move, and starts with an
    /// empty vegetable/food stock.
    fn game_with_d059() -> Game {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let config = Config {
            players: 2,
            seed: 59,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.active_player = 0;
        game.public.players[0].played_cards.push(CARD.to_owned());
        // D059 prints 3 VP, so the cached card score must carry them; the engine
        // validates card_points == the printed points of the played cards on
        // every card anytime action.
        game.public.players[0].card_points = card_definition().points;
        game.public.players[0].supply.vegetable = 0;
        game.public.players[0].supply.food = 0;
        game.public.players[0].pet = None;
        game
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

    /// Contract D059-conversion-rates (vegetable leg): 1 vegetable becomes 3
    /// food and repeated uses stay legal while vegetables remain.
    #[test]
    fn d059_vegetable_converts_to_three_food_repeatedly() {
        let mut game = game_with_d059();
        assert!(game.legal_anytime_actions(0).is_empty());
        assert!(game.apply_free(0, vegetable_exchange()).is_err());

        game.public.players[0].supply.vegetable = 2;
        assert_eq!(effect_indices(&game), vec![VEGETABLE_EFFECT]);
        let offered = game.legal_anytime_actions(0);
        game.apply_free(0, offered[0].clone()).expect("first use");
        assert_eq!(game.public.players[0].supply.vegetable, 1);
        assert_eq!(game.public.players[0].supply.food, 3);

        game.apply_free(0, offered[0].clone()).expect("second use");
        assert_eq!(game.public.players[0].supply.vegetable, 0);
        assert_eq!(game.public.players[0].supply.food, 6);
        assert!(game.legal_anytime_actions(0).is_empty());
    }

    /// Contract D059-conversion-rates (animal legs): one sheep gives 2 food, one
    /// pig gives 3 food and one cattle gives 3 food. The pig is a printed rate
    /// here - the one conversion A060 東洋かまど deliberately lacks.
    #[test]
    fn d059_animals_convert_at_the_printed_rates_and_the_boar_is_included() {
        let mut game = game_with_d059();
        game.public.players[0].pet = Some(Animal::Sheep);
        assert_eq!(effect_indices(&game), vec![SHEEP_EFFECT]);
        let offered = game.legal_anytime_actions(0);
        game.apply_free(0, offered[0].clone()).expect("sheep rate");
        assert_eq!(game.public.players[0].pet, None);
        assert_eq!(game.public.players[0].supply.food, 2);

        game.public.players[0].pet = Some(Animal::Boar);
        assert_eq!(effect_indices(&game), vec![BOAR_EFFECT]);
        let offered = game.legal_anytime_actions(0);
        game.apply_free(0, offered[0].clone()).expect("boar rate");
        assert_eq!(game.public.players[0].pet, None);
        assert_eq!(game.public.players[0].supply.food, 5);

        game.public.players[0].pet = Some(Animal::Cattle);
        assert_eq!(effect_indices(&game), vec![CATTLE_EFFECT]);
        let offered = game.legal_anytime_actions(0);
        game.apply_free(0, offered[0].clone()).expect("cattle rate");
        assert_eq!(game.public.players[0].pet, None);
        assert_eq!(game.public.players[0].supply.food, 8);

        // No animal, no offer: each animal rate needs one animal on the farm.
        assert!(game.legal_anytime_actions(0).is_empty());
        let stale = FreeAction::CardAnytime {
            card_id: CARD.to_owned(),
            effect_index: BOAR_EFFECT,
            payload: AnytimePayload::Simple,
        };
        assert!(game.apply_free(0, stale).is_err());
        assert_eq!(game.public.players[0].supply.food, 8);
    }

    /// The shared V10 boundary still applies: nothing is offered while another
    /// player is to move, and a forced action is refused (b032/D162 profile).
    #[test]
    fn d059_is_closed_outside_the_owners_turn() {
        let mut game = game_with_d059();
        game.public.players[0].supply.vegetable = 1;
        game.public.players[0].pet = Some(Animal::Boar);
        game.public.active_player = 1;
        assert!(game.legal_anytime_actions(0).is_empty());
        assert!(game.apply_free(0, vegetable_exchange()).is_err());
        let player = &game.public.players[0];
        assert_eq!(player.supply.vegetable, 1);
        assert_eq!(player.supply.food, 0);
        assert_eq!(player.pet, Some(Animal::Boar));
    }

    /// The printed Bake Bread rate is the shared minor baking slot, not a
    /// one-unit bake exchange, and the spec records no unresolved field.
    #[test]
    fn d059_bake_rate_is_the_shared_earth_oven_slot() {
        for effect in &card_definition().effects {
            let single_exchange = matches!(
                effect,
                CardEffect::BeforeBakeBreadOptionalExchange { .. }
                    | CardEffect::AfterBakeBreadOptionalExchange { .. }
            );
            assert!(
                !single_exchange,
                "the printed bake rate is a facility rate, not a single exchange"
            );
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D059 spec JSON");
        assert_eq!(spec["review"]["status"], "needs_resolution");
        assert_eq!(spec["review"]["implementation_status"], "in_progress");
        let unresolved: Vec<&str> = spec["review"]["unresolved_fields"]
            .as_array()
            .expect("unresolved_fields")
            .iter()
            .map(|item| item.as_str().expect("unresolved field text"))
            .collect();
        assert_eq!(unresolved.len(), 1);
        assert!(unresolved[0].contains("MinorBakingSlot::EarthOven"));
    }

    /// Issue #3983: the engine play path returns the owned Fireplace to the
    /// supply board. Seat 0 owns Fireplace2, plays D059 from hand on the
    /// Meeting Place minor channel, and the Fireplace is back on the board
    /// exactly once while the card lands in the played area with 3 points.
    #[test]
    fn d059_engine_play_returns_the_fireplace_to_the_supply_board() {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition(CARD).is_some(),
            "D059 must be in the default 2-player deal pool"
        );
        let mut hands: Vec<Vec<String>> = vec![vec![CARD.to_owned()], Vec::new()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut available = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != CARD);
            for hand in &mut hands {
                let count = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(
                    available
                        .by_ref()
                        .take(7 - count)
                        .map(|card| card.id.clone()),
                );
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3983,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("D059 play scenario");
        let market = &mut game.public.improvement_market;
        let position = market
            .iter()
            .position(|improvement| *improvement == Improvement::Fireplace2)
            .expect("Fireplace2 starts on the supply board");
        market.remove(position);
        game.public.players[0]
            .improvements
            .push(Improvement::Fireplace2);

        // Before the play the Earth Oven slot is not owned, so its bake is rejected.
        game.public.players[0].supply.grain = 2;
        let earth = crate::baking_capability::BakingSourceAllocation {
            source: crate::baking_capability::BakingSource::Minor(MinorBakingSlot::EarthOven),
            grain: 2,
        };
        assert!(
            game.preview_registered_baking(0, &[earth]).is_err(),
            "the Earth Oven slot cannot be quoted before D059 is played"
        );

        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        })
        .expect("playing D059 with Fireplace2 owned must succeed");

        // The printed Bake Bread rate is the owned Earth Oven slot.
        let food_before = game.public.players[0].supply.food;
        let quote = game
            .preview_registered_baking(0, &[earth])
            .expect("the played Earth Oven bakes 2 grain");
        assert_eq!(quote.supply.food, food_before + 4);

        let owner = &game.public.players[0];
        assert!(owner.played_cards.iter().any(|id| id == CARD));
        assert_eq!(owner.card_points, 3);
        assert!(
            !owner.improvements.contains(&Improvement::Fireplace2),
            "the returned Fireplace leaves the owner"
        );
        assert_eq!(
            game.public
                .improvement_market
                .iter()
                .filter(|improvement| **improvement == Improvement::Fireplace2)
                .count(),
            1,
            "the Fireplace is back on the supply board exactly once"
        );
        game.validate()
            .expect("valid state after the D059 play returned the Fireplace");
    }
}
