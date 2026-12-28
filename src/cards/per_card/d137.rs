// D137 交易教師 (Trade Teacher) - per-card definition (Issue #3313).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (authoritative transcription: data/bga-card-base-ledger.csv
// `card_text`, mirrored by data/bga-card-specs/D137.json):
//   「アクションスペース「授業」を使用するたび、その後で異なる種類の建設資材を
//     2つまで購入できる。小麦、石材、羊、猪は食料1。牛と野菜は食料2必要。」
// Every time the owner uses the 「授業」 (Lessons) action space, they may
// afterwards buy up to 2 DIFFERENT goods: grain / stone / sheep / wild boar
// cost 1 food each, cattle / vegetable cost 2 food each. Nothing else changes
// hands, so the occupation is a plain played-area card with no cost and no
// printed points; the deal pool takes the 3-/4-player eligibility (2 players:
// no) from the ledger/spec columns, and the leading `MinimumPlayers(3)`
// prerequisite records the same rule on the definition itself (D133/D155
// precedent).
//
// Effect: rides the existing `CardEffect::SpendResource` vocabulary, like its
// siblings D039 / D073 / D133 / D155, so no new effect variant and no new
// dispatcher path is introduced. The printed "up to 2 different goods" is
// encoded declaratively as the 21 legal purchases (6 singles + 15 pairs of
// different kinds, `purchase_options`): one optional owner decision per
// Lessons use, no repeated kind, and the price of every purchase is the sum of
// its printed item prices. The shared handler filters by affordability, pauses
// with `PendingKind::SpendResource`, and `apply_resolved_spend_option` pays and
// grants atomically. Two small vocabulary completions were needed and are
// documented at their definitions:
//   - `SpendResourceOption::gain_animals` / `ResolvedSpendOption::gain_animals`
//     so one purchase can grant two DIFFERENT livestock species (e.g. 1 sheep
//     + 1 wild boar for 2 food), which the single-species `gain_animal` field
//     cannot express;
//   - the Lessons family (`Lessons` + 3-4p `ExtraLessons`) and the own-play
//     exclusion for `spend_resource` after-worker triggers, in
//     `card_events::worker::space_matches_spend_resource` and
//     `spend_resource_after_own_play_allowed`.
//
// Timing/ruling sources and their agreement:
//   - Printed card text (JA) transcribed in the ledger, plus the BGA English
//     card list row "up to 2 different goods" — third-party transcriptions,
//     re-checked 2026-12-09 in data/bga-card-specs/D137.json. The Japanese
//     wiki says 「建設資材」 but immediately lists crops and animals; per the
//     project's BGA-priority reading the six goods are adopted (spec note).
//   - 「授業」 as a space family (base Lessons + 3-4p ExtraLessons): Official
//     Appendix pp. 7-8, and the in-repo precedent of A121/B063/A168
//     (`space_use_extra_action_ops::is_lessons_space`).
//   - Own-play exclusion: the repo decision in docs/rule-decisions.md
//     (2026-12-03, D137 section) says D137 does not apply to the Lessons play
//     that played it, citing the BGA report bug 78314 as circumstantial
//     evidence, and the Unofficial Compendium v4.1 general note "Cards like
//     Work Certificate A082 and Animal Teacher A168 only trigger on turns after
//     the turn it's played". A third-party BGA wiki page
//     (bgagricola.gamewiki.jp/cardshori, 2023-05-23) instead claims cards whose
//     text says 「その後」 DO fire on their own play. No official Lookout
//     clarification was found; this implementation follows the recorded
//     project decision and the A168 implementation so the two Lessons cards
//     stay consistent. Recorded in the spec JSON notes as well.
//
// Spec: data/bga-card-specs/D137.json; contract cases:
// data/bga-card-tests/D137.json (`D137-lesson-buy-materials`,
// `D137-lesson-no-buy`). The ledger keeps `implementation_status:
// not_started` for this wave and the spec JSON must match the ledger
// (scripts/validate_bga_card_specs.py), so the status flip is left to the
// batch step that owns the ledger CSV (D073/D133 precedent).

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination, ResourceAmount,
    SpendResourceOption, SpendResourceTrigger,
};
use crate::model::{Animal, Good, Space};

/// One purchasable item of the printed price table, in printed order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Grain,
    Stone,
    Sheep,
    Boar,
    Cattle,
    Vegetable,
}

impl Item {
    /// Printed food price: 小麦/石材/羊/猪 cost 1, 牛/野菜 cost 2.
    fn food_cost(self) -> u32 {
        match self {
            Self::Grain | Self::Stone | Self::Sheep | Self::Boar => 1,
            Self::Cattle | Self::Vegetable => 2,
        }
    }
}

/// The six printed items, in the order the card lists them.
const ITEMS: [Item; 6] = [
    Item::Grain,
    Item::Stone,
    Item::Sheep,
    Item::Boar,
    Item::Cattle,
    Item::Vegetable,
];

/// Builds the single purchase of `items` (one or two DIFFERENT kinds) as one
/// `SpendResource` option: the cost is the printed price total, the goods and
/// livestock are granted from the general supply.
fn option_for(items: &[Item]) -> SpendResourceOption {
    let food: u32 = items.iter().map(|item| item.food_cost()).sum();
    let mut gain_goods = Vec::new();
    let mut gain_animals = Vec::new();
    for item in items {
        match item {
            Item::Grain => gain_goods.push((Good::Grain, ResourceAmount::Fixed(1))),
            Item::Stone => gain_goods.push((Good::Stone, ResourceAmount::Fixed(1))),
            Item::Vegetable => gain_goods.push((Good::Vegetable, ResourceAmount::Fixed(1))),
            Item::Sheep => gain_animals.push((Animal::Sheep, ResourceAmount::Fixed(1))),
            Item::Boar => gain_animals.push((Animal::Boar, ResourceAmount::Fixed(1))),
            Item::Cattle => gain_animals.push((Animal::Cattle, ResourceAmount::Fixed(1))),
        }
    }
    SpendResourceOption {
        costs: vec![(Good::Food, ResourceAmount::Fixed(food))],
        gain_goods,
        gain_animal: None,
        gain_animals,
        gain_points: 0,
                    fence_cost: 0,
    }
}

/// The 21 printed purchases: every single item plus every pair of two
/// DIFFERENT items (6 + 15). Encoding "up to 2 different goods" as data keeps
/// the shared `SpendResource` pause exact: the owner picks one purchase or
/// declines (`optional`), never the same kind twice, and pays that purchase's
/// printed price.
fn purchase_options() -> Vec<SpendResourceOption> {
    let mut options = Vec::with_capacity(21);
    for (index, item) in ITEMS.iter().enumerate() {
        options.push(option_for(&[*item]));
        for other in &ITEMS[index + 1..] {
            options.push(option_for(&[*item, *other]));
        }
    }
    options
}

/// Returns the CardDefinition for D137 交易教師 (Trade Teacher).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        id: "D137".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            // 3-/4-player card (ledger `eligible_2: no`).
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            },
            // Every 「授業」 use (Lessons + 3-4p ExtraLessons) offers the
            // optional purchase afterwards.
            CardEffect::SpendResource {
                trigger: SpendResourceTrigger::AfterWorkerSpaces {
                    spaces: vec![Space::Lessons],
                    match_market_animal: false,
                },
                options: purchase_options(),
                optional: true,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, default_registry, CardDefinition, CardEffect,
        CardKind, CardRequirement, PostPlayDestination, ResourceAmount, SpendResourceTrigger,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Animal, Config, Game, Good, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    const CARD: &str = "D137";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D137.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D137.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d137_definition_matches_the_printed_card_and_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "no play cost");
        assert_eq!(definition.points, 0, "no printed points");
        assert_eq!(definition.use_limit, None, "no per-game use limit");
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(definition.effects.len(), 2);

        let CardEffect::Prerequisite { rule } = &definition.effects[0] else {
            panic!("D137 starts with its player-count prerequisite");
        };
        assert_eq!(*rule, CardRequirement::MinimumPlayers(3), "3+ players");

        let CardEffect::SpendResource {
            trigger,
            options,
            optional,
        } = &definition.effects[1]
        else {
            panic!("D137's second effect is the printed purchase");
        };
        assert!(*optional, "the printed 「購入できる」 is optional");
        let SpendResourceTrigger::AfterWorkerSpaces {
            spaces,
            match_market_animal,
        } = trigger
        else {
            panic!("the purchase rides the after-worker trigger");
        };
        assert_eq!(
            *spaces,
            vec![Space::Lessons],
            "the 「授業」 space family, 3-4p ExtraLessons included"
        );
        assert!(!*match_market_animal, "no market-animal matching");
        assert_eq!(
            options.len(),
            21,
            "six single items plus fifteen pairs of different items"
        );

        // Every purchase: 1-2 DIFFERENT items, each worth exactly 1 unit, and
        // the food price is the printed price total of its items.
        let mut seen = std::collections::BTreeSet::new();
        for option in options {
            assert!(
                option.gain_animal.is_none(),
                "D137 declares every animal through gain_animals"
            );
            assert_eq!(option.gain_points, 0, "no bonus points");
            let item_count = option.gain_goods.len() + option.gain_animals.len();
            assert!(
                (1..=2).contains(&item_count),
                "each purchase is one or two items: {option:?}"
            );
            let mut printed_price = 0_u32;
            for (good, amount) in &option.gain_goods {
                assert_eq!(*amount, ResourceAmount::Fixed(1), "one unit per item");
                printed_price += match good {
                    Good::Grain | Good::Stone => 1,
                    Good::Vegetable => 2,
                    other => panic!("D137 never buys {other:?}"),
                };
            }
            for (animal, amount) in &option.gain_animals {
                assert_eq!(*amount, ResourceAmount::Fixed(1), "one animal per item");
                printed_price += match animal {
                    Animal::Sheep | Animal::Boar => 1,
                    Animal::Cattle => 2,
                };
            }
            assert_eq!(
                option.costs,
                vec![(Good::Food, ResourceAmount::Fixed(printed_price))],
                "the printed food price of {option:?}"
            );
            let key = format!("{:?}|{:?}", option.gain_goods, option.gain_animals);
            assert!(
                seen.insert(key),
                "each printed purchase appears exactly once: {option:?}"
            );
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D137 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "交易教師");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["bga"]["eligibility"]["2"], "no");
        assert_eq!(spec["bga"]["eligibility"]["3"], "yes");
        assert_eq!(spec["bga"]["eligibility"]["4"], "yes");

        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_worker_space");
        assert_eq!(effect["conditions"][0]["predicate"], "worker_space_used");
        assert_eq!(effect["conditions"][0]["params"]["space"], "lessons");
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["decision_owner"], "owner");
        let params = &effect["steps"][0]["params"];
        assert_eq!(effect["steps"][0]["operation"], "other");
        assert_eq!(params["kind"], "buy_good_choice");
        assert_eq!(params["max_distinct_goods"], 2);
        assert_eq!(
            params["goods"],
            serde_json::json!(["grain", "stone", "sheep", "boar", "cattle", "vegetable"])
        );
        assert_eq!(params["food_cost"]["grain"], 1);
        assert_eq!(params["food_cost"]["stone"], 1);
        assert_eq!(params["food_cost"]["sheep"], 1);
        assert_eq!(params["food_cost"]["boar"], 1);
        assert_eq!(params["food_cost"]["cattle"], 2);
        assert_eq!(params["food_cost"]["vegetable"], 2);

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("D137 contract");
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
        for required in ["D137-lesson-buy-materials", "D137-lesson-no-buy"] {
            assert!(contract.contains(&required), "{required} must stay");
        }
    }

    // Issue #3313 completion condition: the definition is auto-collected by
    // build.rs, registered exactly once, and dealt from the 3-/4-player pools
    // only (the ledger's `eligible_2: no`).
    #[test]
    fn d137_is_collected_once_and_dealt_in_three_and_four_player_pools_only() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "build.rs collects the per-card file exactly once"
        );
        let registry = default_registry();
        let entry = registry
            .get_by_external(CARD)
            .expect("D137 stays catalogued in the default registry");
        assert_eq!(
            entry.to_card_definition(),
            card_definition(),
            "the registry keeps the printed definition"
        );
        use crate::card_pool::Eligibility;
        assert_eq!(entry.review.eligible_at_2, Eligibility::No);
        assert_eq!(entry.review.eligible_at_3, Eligibility::Yes);
        assert_eq!(entry.review.eligible_at_4, Eligibility::Yes);

        assert!(card_set_for_game(3, true).definition(CARD).is_some());
        assert!(card_set_for_game(4, true).definition(CARD).is_some());
        assert!(
            card_set_for_game(2, true).definition(CARD).is_none(),
            "D137 is not printed for 2 players"
        );
    }

    // ---------------- live 3-player game ----------------

    /// A costless, effectless occupation used as the "second occupation" that
    /// keeps D137's Lessons use legal in round 2, independent of which pool
    /// cards happen to have prerequisites.
    const PLAIN_OCC: &str = "D137_SCEN_PLAIN_OCC";

    fn plain_occupation(id: &str) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    /// A three-player game dealt from the real 3-player pool, with D137 and one
    /// plain occupation in seat 0's hand (A127 scenario harness precedent).
    fn d137_three_player_game() -> Game {
        let mut set = card_set_for_game(3, true);
        assert!(set.definition(CARD).is_some(), "D137 is dealt at 3 players");
        assert!(set.definition(PLAIN_OCC).is_none(), "fresh filler id");
        set.definitions.push(plain_occupation(PLAIN_OCC));
        let mut hands = vec![vec![], vec![], vec![]];
        hands[0].push(CARD.to_owned());
        hands[0].push(PLAIN_OCC.to_owned());
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut remaining = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != CARD && card.id != PLAIN_OCC);
            for hand in &mut hands {
                // Count, not `any`: seat 0 already holds two occupations
                // (D137 itself plus the plain filler occupation).
                let filled = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(remaining.by_ref().take(7 - filled).map(|card| card.id.clone()));
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 3,
                seed: 137,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .expect("3-player D137 setup")
    }

    fn play_occ(space: Space, card_id: &str) -> Action {
        Action {
            space,
            detail: Detail::PlayOccupation {
                card_id: card_id.to_owned(),
            },
        }
    }

    fn work(space: Space) -> Action {
        Action {
            space,
            detail: Detail::None,
        }
    }

    fn take_plain(game: &mut Game, space: Space) {
        let tr = game
            .apply_with_decisions(work(space))
            .unwrap_or_else(|err| panic!("plain use of {space:?} must succeed: {err}"));
        assert_eq!(
            tr,
            Transition::Completed,
            "a plain resource space never pauses ({space:?})"
        );
        assert!(!game.has_pending());
    }

    /// Plays plain resource workers until the current round ends. Every filler
    /// space is always available and needs no detail, so one round needs at
    /// most one distinct space per remaining worker.
    fn finish_round_plain(game: &mut Game, spaces: &[Space]) {
        let round = game.public.round;
        let mut next = 0;
        while game.public.round == round {
            assert!(next < spaces.len(), "enough filler spaces for one round");
            take_plain(game, spaces[next]);
            next += 1;
        }
    }

    /// Round 1: seat 0 plays D137 itself on Lessons (the first occupation is
    /// free), then the round is finished with plain spaces so seat 0 may use
    /// the Lessons family again in round 2 with `food` in stock.
    fn d137_ready_for_second_lessons(food: u32) -> Game {
        let mut game = d137_three_player_game();
        let tr = game
            .apply_with_decisions(play_occ(Space::Lessons, CARD))
            .expect("D137 is a costless occupation");
        assert_eq!(tr, Transition::Completed, "D137 never buys on its own play");
        assert!(!game.has_pending());
        finish_round_plain(
            &mut game,
            &[
                Space::Forest,
                Space::ClayPit,
                Space::ReedBank,
                Space::Fishing,
                Space::DayLaborer,
            ],
        );
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.active_player, 0);
        game.public.players[0].supply.set(Good::Food, food);
        game
    }

    /// The plain costless occupation seat 0 holds for its second Lessons use
    /// (D137 itself is already played by then).
    fn hand_occupation(game: &Game, seat: usize) -> String {
        let id = PLAIN_OCC.to_owned();
        assert!(
            game.cards.hands[seat].contains(&id),
            "the plain occupation is still in seat {seat}'s hand"
        );
        id
    }

    /// The D137 purchase pause: source card, affordable options, optionality.
    fn spend_pause(tr: &Transition) -> (&str, &[crate::cards::ResolvedSpendOption], bool) {
        let Transition::Paused(decision) = tr else {
            panic!("expected the D137 purchase pause, got {tr:?}");
        };
        let PendingKind::SpendResource {
            source_card,
            options,
            optional,
        } = &decision.kind
        else {
            panic!("unexpected pending kind: {:?}", decision.kind);
        };
        (source_card.as_str(), options, *optional)
    }

    /// Issue #3313 contract `D137-lesson-buy-materials`: after a Lessons use the
    /// owner buys exactly 2 food worth of goods (grain + stone) and receives
    /// one of each.
    #[test]
    fn d137_real_lessons_combined_purchase_notifies_actual_grain_receipt_once() {
        let set = card_set_for_game(4, true);
        let featured = ["C120", CARD, "D156", "B021"];
        let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![], vec![], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut deck = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
            for (seat, hand) in hands.iter_mut().enumerate() {
                let reserved = if seat == 0 {
                    if kind == CardKind::Occupation { 3 } else { 1 }
                } else { 0 };
                hand.extend(deck.by_ref().take(7 - reserved).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 4,
                seed: 137,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        let work = |game: &mut Game, seat, space, detail| {
            assert_eq!(game.public.active_player, seat);
            assert!(game.legal_spaces().contains(&space));
            game.apply(Action { space, detail }).unwrap();
        };
        let occupation = |id: &str| Detail::PlayOccupation { card_id: id.into() };
        for round in 1..=2 {
            work(&mut game, 0, Space::Lessons, occupation(if round == 1 { "C120" } else { CARD }));
            for (seat, space) in [Space::ClayPit, Space::ReedBank, Space::Grove].into_iter().enumerate() {
                work(&mut game, seat + 1, space, Detail::None);
            }
            if round == 1 {
                work(&mut game, 0, Space::Forest, Detail::None);
            } else {
                work(&mut game, 0, Space::MeetingPlace, Detail::PlayMinor { card_id: "B021".into() });
            }
            for (seat, space) in [Space::DayLaborer, Space::GrainSeeds, Space::Hollow].into_iter().enumerate() {
                work(&mut game, seat + 1, space, Detail::None);
            }
        }
        assert_eq!(game.public.round, 3);
        work(&mut game, 0, Space::Fishing, Detail::None);
        for (seat, space) in [Space::ClayPit, Space::ReedBank, Space::Grove].into_iter().enumerate() {
            work(&mut game, seat + 1, space, Detail::None);
        }
        let t = game.apply_with_decisions(Action { space: Space::Lessons, detail: occupation("D156") }).unwrap();
        let Transition::Paused(decision) = t else { panic!("D137 must offer its owner a purchase"); };
        assert_eq!(decision.player, 0);
        let PendingKind::SpendResource { source_card, options, optional } = &decision.kind else { panic!("unexpected D137 decision"); };
        assert_eq!(source_card, CARD);
        assert!(*optional);
        let index = options.iter().position(|option| {
            option.gain_goods.len() == 2
                && option.gain_goods.contains(&(Good::Grain, 1))
                && option.gain_goods.contains(&(Good::Stone, 1))
                && option.gain_animals.is_empty()
        }).unwrap();
        let before = game.public.players[0].supply.clone();
        let mut declined = game.clone();
        let declined_done = declined
            .resolve_pending_and_resume(PendingResolution::SpendResource { option_index: None })
            .unwrap();
        assert!(matches!(declined_done, Transition::Completed));
        assert_eq!(declined.public.players[0].supply, before);
        assert_eq!(declined.public.card_accumulations[&0]["C120"][&Good::Clay], 8);
        assert_eq!(declined.public.card_accumulations[&0]["B021"][&Good::Food], 4);
        assert_eq!(
            Game::load_json(&declined.save_json().unwrap()).unwrap().public,
            declined.public
        );
        let done = game
            .resolve_pending_and_resume(PendingResolution::SpendResource { option_index: Some(index) })
            .unwrap();
        assert!(matches!(done, Transition::Completed));
        let supply = &game.public.players[0].supply;
        assert_eq!(supply.grain, before.grain + 1);
        assert_eq!(supply.stone, before.stone + 1);
        assert_eq!(supply.clay, before.clay + 1);
        assert_eq!(supply.food, before.food - 1);
        assert_eq!(game.public.card_accumulations[&0]["C120"][&Good::Clay], 7);
        assert_eq!(game.public.card_accumulations[&0]["B021"][&Good::Food], 3);
        assert_eq!(
            Game::load_json(&game.save_json().unwrap()).unwrap().public,
            game.public
        );
    }

    #[test]
    fn d137_contract_lesson_buy_materials() {
        let mut game = d137_ready_for_second_lessons(6);
        let filler = hand_occupation(&game, 0);
        let tr = game
            .apply_with_decisions(play_occ(Space::Lessons, &filler))
            .expect("the second occupation on Lessons");
        let (source_card, options, optional) = spend_pause(&tr);
        assert_eq!(source_card, CARD);
        assert!(optional, "the printed purchase is a may");
        assert_eq!(
            options.len(),
            21,
            "5 food after the occupation fee covers every printed purchase"
        );
        let grain_and_stone = options
            .iter()
            .position(|option| {
                option.costs == vec![(Good::Food, 2)]
                    && option.gain_goods == vec![(Good::Grain, 1), (Good::Stone, 1)]
                    && option.gain_animals.is_empty()
            })
            .expect("the printed grain + stone purchase for 2 food");

        assert_eq!(
            game.resolve_pending_and_resume(PendingResolution::SpendResource {
                option_index: Some(grain_and_stone),
            })
            .expect("the chosen purchase resolves"),
            Transition::Completed
        );
        let player = &game.public.players[0];
        assert_eq!(
            player.supply.get(Good::Food),
            3,
            "6 food - 1 occupation fee - 2 for the purchase"
        );
        assert_eq!(player.supply.get(Good::Grain), 1, "the bought grain");
        assert_eq!(player.supply.get(Good::Stone), 1, "the bought stone");
        assert_eq!(player.supply.get(Good::Vegetable), 0, "nothing else");
        assert_eq!(player.animal_count(Animal::Sheep), 0, "no livestock");
        assert!(game.validate().is_ok(), "the state stays valid");
    }

    /// Issue #3313 contract `D137-lesson-no-buy`: with no food left after the
    /// occupation fee nothing is affordable, so the trigger stays silent and
    /// nothing changes — the purchase is optional and never mandatory.
    #[test]
    fn d137_contract_lesson_no_buy() {
        let mut game = d137_ready_for_second_lessons(1);
        let filler = hand_occupation(&game, 0);
        let tr = game
            .apply_with_decisions(play_occ(Space::Lessons, &filler))
            .expect("the 1-food occupation fee is payable");
        assert_eq!(
            tr,
            Transition::Completed,
            "no affordable purchase never opens a window"
        );
        assert!(!game.has_pending());
        let player = &game.public.players[0];
        assert_eq!(player.supply.get(Good::Food), 0, "only the fee was paid");
        assert_eq!(player.supply.get(Good::Grain), 0);
        assert_eq!(player.supply.get(Good::Stone), 0);
        assert_eq!(player.supply.get(Good::Vegetable), 0);
        assert_eq!(player.animal_count(Animal::Sheep), 0);
        assert_eq!(player.animal_count(Animal::Boar), 0);
        assert_eq!(player.animal_count(Animal::Cattle), 0);
        assert!(game.validate().is_ok(), "the state stays valid");
    }

    /// Declining the offer leaves the stock untouched, like every other
    /// optional `spend_resource` card.
    #[test]
    fn d137_declining_buys_nothing() {
        let mut game = d137_ready_for_second_lessons(6);
        let filler = hand_occupation(&game, 0);
        let tr = game
            .apply_with_decisions(play_occ(Space::Lessons, &filler))
            .expect("the second occupation on Lessons");
        let (_, options, _) = spend_pause(&tr);
        assert_eq!(options.len(), 21);
        assert_eq!(
            game.resolve_pending_and_resume(PendingResolution::SpendResource { option_index: None })
                .expect("declining resolves"),
            Transition::Completed
        );
        let player = &game.public.players[0];
        assert_eq!(player.supply.get(Good::Food), 5, "only the fee was paid");
        assert_eq!(player.supply.get(Good::Grain), 0);
        assert_eq!(player.supply.get(Good::Stone), 0);
        assert_eq!(player.animal_count(Animal::Boar), 0);
        assert!(game.validate().is_ok(), "the state stays valid");
    }

    /// One purchase may take two DIFFERENT livestock species (the printed
    /// 「異なる種類の…2つまで」): 1 sheep + 1 wild boar for 2 food, both housed
    /// on the owner's empty stables.
    #[test]
    fn d137_can_buy_two_different_animals_in_one_purchase() {
        let mut game = d137_ready_for_second_lessons(6);
        game.public.players[0].farm[6].stable = true;
        game.public.players[0].farm[7].stable = true;
        let filler = hand_occupation(&game, 0);
        let tr = game
            .apply_with_decisions(play_occ(Space::Lessons, &filler))
            .expect("the second occupation on Lessons");
        let (_, options, _) = spend_pause(&tr);
        let sheep_and_boar = options
            .iter()
            .position(|option| {
                option.costs == vec![(Good::Food, 2)]
                    && option.gain_animals == vec![(Animal::Sheep, 1), (Animal::Boar, 1)]
                    && option.gain_goods.is_empty()
            })
            .expect("the printed sheep + wild boar purchase for 2 food");
        assert_eq!(
            game.resolve_pending_and_resume(PendingResolution::SpendResource {
                option_index: Some(sheep_and_boar),
            })
            .expect("the two-animal purchase resolves"),
            Transition::Completed
        );
        let player = &game.public.players[0];
        assert_eq!(player.supply.get(Good::Food), 3, "1 fee + 2 food purchase");
        assert_eq!(player.animal_count(Animal::Sheep), 1, "the bought sheep");
        assert_eq!(player.animal_count(Animal::Boar), 1, "the bought wild boar");
        assert_eq!(player.animal_count(Animal::Cattle), 0);
        assert!(game.validate().is_ok(), "the state stays valid");
    }

    /// The trigger is the whole 「授業」 family: the 3-player `ExtraLessons`
    /// space offers the same purchase in the same round.
    #[test]
    fn d137_triggers_on_the_extra_lessons_space_too() {
        let mut game = d137_three_player_game();
        let tr = game
            .apply_with_decisions(play_occ(Space::Lessons, CARD))
            .expect("D137 on Lessons is free");
        assert_eq!(tr, Transition::Completed);
        take_plain(&mut game, Space::Forest);
        take_plain(&mut game, Space::ClayPit);
        game.public.players[0].supply.set(Good::Food, 3);
        let filler = hand_occupation(&game, 0);
        // 3-player ExtraLessons occupation cost is 2 food.
        let tr = game
            .apply_with_decisions(play_occ(Space::ExtraLessons, &filler))
            .expect("the ExtraLessons occupation");
        let (source_card, options, _) = spend_pause(&tr);
        assert_eq!(source_card, CARD);
        assert_eq!(
            options.len(),
            4,
            "1 food left after the 2-food fee buys only the four 1-food items"
        );
        for option in options {
            assert_eq!(option.costs, vec![(Good::Food, 1)]);
            assert_eq!(
                option.gain_goods.len() + option.gain_animals.len(),
                1,
                "no 2-item purchase fits in 1 food"
            );
        }
        assert_eq!(
            game.resolve_pending_and_resume(PendingResolution::SpendResource { option_index: None })
                .expect("declining resolves"),
            Transition::Completed
        );
        assert_eq!(game.public.players[0].supply.get(Good::Food), 1);
        assert!(game.validate().is_ok(), "the state stays valid");
    }

    /// Only the Lessons family triggers: an ordinary resource space after D137
    /// is in play opens no purchase window.
    #[test]
    fn d137_stays_silent_on_other_action_spaces() {
        let mut game = d137_ready_for_second_lessons(6);
        let tr = game
            .apply_with_decisions(work(Space::Forest))
            .expect("Forest is playable");
        assert_eq!(tr, Transition::Completed, "Forest is not a Lessons space");
        assert!(!game.has_pending());
        let player = &game.public.players[0];
        assert_eq!(player.supply.get(Good::Food), 6, "nothing was bought");
        assert_eq!(
            player.supply.get(Good::Wood),
            3,
            "the ordinary Forest accumulation, nothing bought"
        );
        assert!(game.validate().is_ok(), "the state stays valid");
    }
}
