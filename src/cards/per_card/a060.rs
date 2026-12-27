// A060 東洋かまど (Oriental Fireplace) - per-card definition (Issue #3125).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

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
/// The ledger row is the operating authority: one printed point, a returned
/// Fireplace or Cooking Hearth as the printed cost (modelled as the
/// prerequisite below), and three conversions the owner may use at any time
/// (1 vegetable ->
/// 4 food, 1 sheep -> 3 food, 1 cattle -> 5 food; the pig is excluded) plus a
/// Bake Bread conversion (1 grain -> 2 food). The printed wording is sourced
/// from data/bga-card-specs/A060.json references (Lookout Farmers of the Moor
/// RE rules PDF, Compendium v4.1, PlayAgricola id 8237) and the BGA wiki card
/// page https://agricola.cloudfree.jp/?p=3365.
///
/// Implemented here with existing vocabulary only (no new variants):
/// - the printed return cost (one Fireplace or Cooking Hearth) is modelled
///   the way D059 掘り土窯 and D060 大製陶所 model their return costs: as
///   `CardRequirement::HasImprovementAnyOf` over the four returnable
///   improvements named in the spec `play.cost_expr` (`fireplace_2` /
///   `fireplace_3` / `hearth_4` / `hearth_5`), because a return *cost* has no
///   `CardDefinition::cost` / `PlayCostAtom` representation (`PlayCostAtom`
///   only carries goods, animals and stables). The prerequisite only reads
///   ownership; executing the return is the V08 engine task below.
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
/// The printed cost is executed by the play dispatcher
/// (`src/card_events/dispatch/play.rs`): after the Replace prerequisite sees
/// the owned hearth, one Fireplace or Cooking Hearth is returned to the
/// major-improvement supply board. The registry deals the card through its
/// minor card back while `multi_role_card_ops` records its dual
/// minor/major role. The Bake Bread facility rate rides the typed baking
/// source registry (`MinorBakingSlot::OrientalFireplace`): one grain becomes
/// two food for any number of grain in a Bake Bread action.
///
/// Spec: data/bga-card-specs/A060.json, test contract:
/// data/bga-card-tests/A060.json.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A060".to_owned(),
        kind: CardKind::MultiType,
        // The printed cost is a returned improvement; see the doc comment.
        cost: vec![],
        points: 1,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::HasImprovementAnyOf {
                    improvements: vec![
                        Improvement::Fireplace2,
                        Improvement::Fireplace3,
                        Improvement::Hearth4,
                        Improvement::Hearth5,
                    ],
                },
            },
            CardEffect::Anytime(own_turn_envelope(vegetable_action())),
            CardEffect::Anytime(own_turn_envelope(sheep_action())),
            CardEffect::Anytime(own_turn_envelope(cattle_action())),
            CardEffect::Passive {
                rule: PassiveRule::MinorBakingSlot(MinorBakingSlot::OrientalFireplace),
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::action_timing_ops::{FarmAnimalExchangeOption, FarmAnimalExchangeRule};
    use crate::baking_capability::{
        BakingSource, BakingSourceAllocation, MinorBakingSlot,
    };
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, default_registry,
        verified_band_a_cards, verified_basic_card_set, AnytimeActionKind, AnytimeFrequency,
        AnytimeSpec, AnytimeWindowKind, CardDefinition, CardEffect, CardKind, CardRequirement,
        CardSet, CommitBoundary, PassiveRule, PostPlayDestination,
    };
    use crate::engine::{Action, AnytimePayload, Detail, FreeAction};
    use crate::model::{Animal, Config, Game, Good, Improvement, Player, RoundCard, Space};
    use crate::multi_role_card_ops::{
        counts_as_major_improvement, major_improvement_count, roles_satisfy_minimums, CardRole,
    };
    use crate::multi_type_hearth_ops::{
        multi_type_improvement_contribution, oriental_fireplace_anytime_rate, HearthConvertible,
        MultiTypeCountChoice, ORIENTAL_FIREPLACE_VP,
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

    /// Effect index of the printed 「かまどか調理場を返す」 prerequisite.
    const PREREQUISITE_EFFECT: usize = 0;
    /// Effect index of the vegetable rate.
    const VEGETABLE_EFFECT: u8 = 1;
    /// Effect index of the sheep rate.
    const SHEEP_EFFECT: u8 = 2;
    /// Effect index of the cattle rate.
    const CATTLE_EFFECT: u8 = 3;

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
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MultiType);
        assert!(
            definition.cost.is_empty(),
            "the cost is a returned improvement"
        );
        assert_eq!(definition.points, ORIENTAL_FIREPLACE_VP as i32);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);

        // Prerequisites: a Fireplace or Cooking Hearth to return (the spec
        // `play.cost_expr` options), modelled as ownership like D059/D060.
        assert_eq!(definition.effects.len(), 5);
        match &definition.effects[PREREQUISITE_EFFECT] {
            CardEffect::Prerequisite { rule } => {
                let expected = CardRequirement::HasImprovementAnyOf {
                    improvements: vec![
                        Improvement::Fireplace2,
                        Improvement::Fireplace3,
                        Improvement::Hearth4,
                        Improvement::Hearth5,
                    ],
                };
                assert_eq!(rule, &expected);
            }
            other => panic!("unexpected A060 prerequisite effect: {other:?}"),
        }

        let vegetable = anytime(&definition, usize::from(VEGETABLE_EFFECT));
        let sheep = anytime(&definition, usize::from(SHEEP_EFFECT));
        let cattle = anytime(&definition, usize::from(CATTLE_EFFECT));
        for spec in [vegetable, sheep, cattle] {
            assert_eq!(spec.allowed_windows.len(), 2);
            assert!(spec
                .allowed_windows
                .contains(&AnytimeWindowKind::OwnTurnBeforeWork));
            assert!(spec
                .allowed_windows
                .contains(&AnytimeWindowKind::OwnTurnAfterWork));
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

        for effect in &definition.effects[1..4] {
            assert!(matches!(effect, CardEffect::Anytime(_)));
        }
        assert_eq!(
            definition.effects[4],
            CardEffect::Passive {
                rule: PassiveRule::MinorBakingSlot(MinorBakingSlot::OrientalFireplace),
            }
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A060 spec JSON");
        assert_eq!(spec["identity"]["kind"], "multi_type");
        assert_eq!(spec["identity"]["name_ja"], "東洋かまど");
        assert_eq!(spec["play"]["printed_points"], 1);
        assert_eq!(
            spec["play"]["cost_expr"]["item"]["kind"],
            "return_improvement"
        );
        assert_eq!(
            spec["play"]["cost_expr"]["item"]["options"],
            serde_json::json!(["fireplace_2", "fireplace_3", "hearth_4", "hearth_5"])
        );
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(
            spec["review"]["unresolved_fields"].as_array().map(Vec::len),
            Some(0)
        );
        assert_eq!(spec["review"]["status"], "needs_resolution");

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

    /// The printed 「かまどか調理場を返す」 cost is expressed as ownership of
    /// one of the four returnable improvements (spec `play.cost_expr`
    /// options): a player with any of them may play the card, a player with
    /// only a non-returnable improvement (or none) may not, and the
    /// prerequisite reads ownership only — nothing is returned yet (the V08
    /// return execution stays open, see the card doc comment).
    #[test]
    fn a060_return_prerequisite_needs_a_fireplace_or_a_cooking_hearth() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let definition = card_definition();

        for improvement in [
            Improvement::Fireplace2,
            Improvement::Fireplace3,
            Improvement::Hearth4,
            Improvement::Hearth5,
        ] {
            let mut owner = Player::new(0, 0);
            owner.improvements.push(improvement);
            assert!(
                can_play(&set, &definition, &owner, 1, 0),
                "{improvement:?} is a printed return cost"
            );
            // The prerequisite only reads ownership: nothing is returned.
            assert_eq!(owner.improvements, vec![improvement]);
        }

        for improvement in [
            Improvement::ClayOven,
            Improvement::StoneOven,
            Improvement::Well,
        ] {
            let mut owner = Player::new(0, 0);
            owner.improvements.push(improvement);
            assert!(
                !can_play(&set, &definition, &owner, 1, 0),
                "{improvement:?} cannot pay this card's printed return cost"
            );
        }

        let bare = Player::new(0, 0);
        assert!(!can_play(&set, &definition, &bare, 1, 0));
    }

    #[test]
    fn a060_is_collected_and_dealt_through_its_minor_card_back() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains.
        let collected = all_per_card_definitions();
        assert_eq!(
            collected.iter().find(|card| card.id == CARD),
            Some(&card_definition())
        );
        assert!(verified_band_a_cards().iter().any(|card| card.id == CARD));

        let registry = default_registry();
        assert!(registry.get_by_external(CARD).is_some());
        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            let dealt = set.definition(CARD).expect("A060 is dealt");
            assert_eq!(dealt.kind, CardKind::MinorImprovement);
        }
    }

    #[test]
    fn a060_counts_as_either_one_minor_or_one_major_never_both() {
        let definitions = vec![card_definition()];
        let mut owner = Player::new(0, 0);
        owner.played_cards.push(CARD.to_owned());
        assert!(counts_as_major_improvement(&definitions, CARD));
        assert_eq!(major_improvement_count(&definitions, &owner), 1);
        assert!(!roles_satisfy_minimums(
            &definitions,
            &owner.played_cards,
            &[
                (CardRole::MinorImprovement, 1),
                (CardRole::MajorImprovement, 1),
            ]
        ));
        assert_eq!(
            multi_type_improvement_contribution(MultiTypeCountChoice::AsMinorImprovement),
            (1, 0)
        );
        assert_eq!(
            multi_type_improvement_contribution(MultiTypeCountChoice::AsMajorImprovement),
            (0, 1)
        );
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
        // A060 prints 1 VP, so the cached card score must carry it; the engine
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

    /// Contract A060-conversion (vegetable leg): 1 vegetable becomes 4 food and
    /// repeated uses stay legal while vegetables remain.
    #[test]
    fn a060_vegetable_converts_to_four_food_repeatedly() {
        let mut game = game_with_a060();
        assert!(game.legal_anytime_actions(0).is_empty());
        assert!(game.apply_free(0, vegetable_exchange()).is_err());

        game.public.players[0].supply.vegetable = 2;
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
        let mut game = game_with_a060();
        game.public.players[0].pet = Some(Animal::Sheep);
        assert_eq!(effect_indices(&game), vec![SHEEP_EFFECT]);
        let offered = game.legal_anytime_actions(0);
        game.apply_free(0, offered[0].clone()).expect("sheep rate");
        assert_eq!(game.public.players[0].pet, None);
        assert_eq!(game.public.players[0].supply.food, 3);

        game.public.players[0].pet = Some(Animal::Cattle);
        assert_eq!(effect_indices(&game), vec![CATTLE_EFFECT]);
        let offered = game.legal_anytime_actions(0);
        game.apply_free(0, offered[0].clone()).expect("cattle rate");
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

    // ---------------- engine play, return cost, bake bread ----------------

    /// Two-player game from the default deal pool with A060 in seat 0's hand
    /// and the selected hearth taken off the supply board into that seat's
    /// improvements. The pool deals A060 through its minor card back.
    fn a060_play_game_with(hearth: Improvement) -> Game {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition(CARD).is_some(),
            "A060 must be in the default 2-player deal pool"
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
                seed: 4060,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("A060 play scenario");
        let market = &mut game.public.improvement_market;
        let position = market
            .iter()
            .position(|improvement| *improvement == hearth)
            .expect("hearth starts on the supply board");
        market.remove(position);
        game.public.players[0].improvements.push(hearth);
        game
    }

    /// Contract A060-conversion: A060 is played from hand via the Minor
    /// Improvement action by returning a Fireplace to the supply board.
    #[test]
    fn a060_engine_play_via_minor_improvement_returns_the_hearth() {
        let mut game = a060_play_game_with(Improvement::Fireplace2);
        game.public.players[0].supply.grain = 1;
        assert!(
            game.detail_hints(Space::MeetingPlace)
                .minors
                .iter()
                .any(|id| id == CARD),
            "A060 is offered from the Minor Improvement action"
        );
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        })
        .expect("playing A060 with Fireplace2 owned must succeed");

        let owner = &game.public.players[0];
        assert!(owner.played_cards.iter().any(|id| id == CARD));
        assert_eq!(owner.card_points, 1);
        assert!(!owner.improvements.contains(&Improvement::Fireplace2));
        assert_eq!(
            game.public
                .improvement_market
                .iter()
                .filter(|improvement| **improvement == Improvement::Fireplace2)
                .count(),
            1,
            "the returned Fireplace is back on the supply board exactly once"
        );
        assert!(
            game.pending.is_none(),
            "A060 has no on-play bake grant even when grain is held"
        );
        assert_eq!(game.public.players[0].supply.grain, 1);
        game.validate()
            .expect("valid state after the A060 minor-improvement play");
    }

    /// Contract A060-play-via-major-or-minor: A060 is also played from the
    /// Major Improvement action space, returning a Cooking Hearth.
    #[test]
    fn a060_engine_play_via_major_improvement_returns_the_hearth() {
        let mut game = a060_play_game_with(Improvement::Hearth4);
        assert!(!game.public.revealed.contains(&RoundCard::MajorImprovement));
        let hidden = game
            .hidden_round_deck
            .iter()
            .position(|card| *card == RoundCard::MajorImprovement)
            .expect("Major Improvement is in the round deck");
        game.hidden_round_deck.remove(hidden);
        let swapped = game.public.revealed.remove(0);
        game.hidden_round_deck.push(swapped);
        game.public.revealed.push(RoundCard::MajorImprovement);
        assert!(
            game.detail_hints(Space::MajorImprovement)
                .minors
                .iter()
                .any(|id| id == CARD),
            "A060 is offered from the Major Improvement action"
        );

        game.apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        })
        .expect("playing A060 through the Major Improvement action must succeed");

        let owner = &game.public.players[0];
        assert!(owner.played_cards.iter().any(|id| id == CARD));
        assert_eq!(owner.card_points, 1);
        assert!(!owner.improvements.contains(&Improvement::Hearth4));
        assert_eq!(
            game.public
                .improvement_market
                .iter()
                .filter(|improvement| **improvement == Improvement::Hearth4)
                .count(),
            1,
            "the returned Cooking Hearth is back on the supply board exactly once"
        );
        game.validate()
            .expect("valid state after the A060 major-improvement play");
    }

    /// Contract A060-bread: A060 is a registered Bake Bread facility that
    /// converts any number of grain at 1 grain -> 2 food in one Bake Bread
    /// action.
    #[test]
    fn a060_bakes_grain_to_two_food_each() {
        let mut game = game_with_a060();
        game.public.players[0].supply.grain = 2;
        game.public.players[0].supply.food = 0;
        game.apply(Action {
            space: Space::GrainUtilization,
            detail: Detail::BakeWithSources {
                baking: vec![BakingSourceAllocation {
                    source: BakingSource::Minor(MinorBakingSlot::OrientalFireplace),
                    grain: 2,
                }],
            },
        })
        .expect("A060 must bake two grain in one Bake Bread action");
        assert_eq!(game.public.players[0].supply.grain, 0);
        assert_eq!(game.public.players[0].supply.food, 4);
    }

    /// The shared V10 boundary still applies: nothing is offered while another
    /// player is to move, and a forced action is refused (b032/D162 profile).
    #[test]
    fn a060_is_closed_outside_the_owners_turn() {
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
