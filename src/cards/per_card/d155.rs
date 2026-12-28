// D155 黒檀細工職人 (Ebonist) - per-card definition (Issue #3119).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (source of truth: data/bga-card-base-ledger.csv row D155
// `card_text`): 「収穫のたび、このカードを使ってちょうど木材1を食料1小麦1に換えられる。」
// ("Each harvest, you may use this card to exchange exactly 1 wood for
// 1 food and 1 grain.")
//
// Identity (ledger row + data/bga-card-specs/D155.json): occupation, no
// play cost, no printed prerequisite (`play.prerequisites` is `[]`), 0
// printed points, `post_play = played_area`. Printed for 4 players only
// (ledger/spec `eligible_2/3: no`, `eligible_4: yes`; Consul Dirigens
// eligibility), declared as the leading
// `Prerequisite { MinimumPlayers(4) }` exactly like B157 塩作り — the
// deal pool takes player-count eligibility from the ledger columns, and the
// prerequisite records the same rule on the definition itself.
//
// Effect: rides the existing `CardEffect::SpendResource` vocabulary, so no
// new variant and no dispatcher/band change is needed. The option pays
// exactly 1 wood and grants 1 food + 1 grain; `optional: true` keeps the
// exchange an owner choice. `SpendResourceTrigger::HarvestFeeding` runs
// plan-driven through `harvest::execute_harvest_spend_resources`
// (`FeedingPlan::spend_choices` carries at most ONE index per card per
// harvest, which is the printed 「収穫のたび…ちょうど木材1」 cap); a declined
// plan (no entry) and an owner without 1 wood (affordability check) both
// resolve to nothing, never a partial payment. The window runs before the
// meal payment, so the gained food can feed the family. The generic event
// scans stay dormant for harvest triggers (registry `continue`,
// `effect_condition_holds == false`), which is why the registry indexes no
// event candidate for this card.
//
// Timing reading (spec `review.notes`: 「解釈確定（Compendium v4.1）:
// 各収穫中に1回、木1を食料1と小麦1に変換できる」): the printed text names no
// harvest sub-phase (「収穫のたび」), so the exchange is placed in the feeding
// phase — D133's printed 「収穫の食料供給フェイズで」 exchange resolves
// there, the sibling E153 石の彫刻家 (「各収穫時に…」, the same
// once-per-harvest reading) is implemented there (src/cards/band_e.rs and
// harvest::execute_harvest_feeding_exchanges), and the pre-meal window is
// where converted food matters. Any other sub-phase reading is not settled
// by the checked sources; this choice follows the existing implementation
// of the same phrasing rather than a new guess.
//
// Spec: data/bga-card-specs/D155.json (`review.status = bga_checked`,
// test case `D155-harvest-exchange`), contract:
// data/bga-card-tests/D155.json. The spec and ledger both record
// `implementation_status: tested` (`scripts/validate_bga_card_specs.py`).
// Rule
// sources recorded by the row: Consul Dirigens rules (official Asmodee PDF
// in the ledger `eligibility_source_url` column), agricola.cloudfree.jp
// ?p=2766 (third-party wiki, secondary) and the Unofficial Compendium v4.1
// (compiled rulings, secondary).
//
// Registered through build.rs's per-card collector: `verified_band_a_cards`
// appends `all_per_card_definitions()`, so D155 joins the default registry
// pool without touching any band file.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination, ResourceAmount,
    SpendResourceOption, SpendResourceTrigger,
};
use crate::model::Good;

/// Returns the CardDefinition for D155 黒檀細工職人 (Ebonist).
///
/// Occupation, no cost, 0 printed points; the leading
/// `MinimumPlayers(4)` prerequisite records the ledger's 4-player-only
/// eligibility. One optional `SpendResource` option exchanges exactly
/// 1 wood for 1 food and 1 grain once per harvest in the feeding phase —
/// see the file header for sources and the timing reading.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D155".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4),
            },
            CardEffect::SpendResource {
                trigger: SpendResourceTrigger::HarvestFeeding,
                options: vec![SpendResourceOption {
                    costs: vec![(Good::Wood, ResourceAmount::Fixed(1))],
                    gain_goods: vec![
                        (Good::Food, ResourceAmount::Fixed(1)),
                        (Good::Grain, ResourceAmount::Fixed(1)),
                    ],
                    gain_animal: None,
                    gain_animals: Vec::new(),
                    gain_points: 0,
                    fence_cost: 0,
                }],
                optional: true,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::breeding::BreedingPlan;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, default_registry, CardDefinition,
        CardEffect, CardKind, CardRequirement, CardSet, PostPlayDestination, ResourceAmount,
        SpendResourceTrigger,
    };
    use crate::harvest::FeedingPlan;
    use crate::model::{Config, Game, Good};

    const CARD: &str = "D155";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D155.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D155.json"
    ));

    #[test]
    fn d155_real_harvest_grain_receipt_notifies_c120_and_b021() {
        use crate::engine::{Action, Detail};
        use crate::harvest::HarvestDetailPolicy;
        use crate::model::{Observation, Space};

        struct Exchange(bool);
        impl HarvestDetailPolicy for Exchange {
            fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
                let mut plan = FeedingPlan::default();
                if self.0 && obs.player_id == 0 {
                    plan.spend_choices.insert(CARD.to_owned(), 0);
                }
                plan
            }
        }

        let set = card_set_for_game(4, true);
        let featured = ["C120", CARD, "B021"];
        let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![], vec![], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut deck = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
            for (seat, hand) in hands.iter_mut().enumerate() {
                let reserved = if seat == 0 {
                    if kind == CardKind::Occupation {
                        2
                    } else {
                        1
                    }
                } else {
                    0
                };
                hand.extend(deck.by_ref().take(7 - reserved).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 4,
                seed: 156,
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
        let occupation = |id: &str| Detail::PlayOccupation {
            card_id: id.into(),
        };
        for round in 1..=4 {
            assert_eq!(game.public.round, round);
            match round {
                1 => work(&mut game, 0, Space::Lessons, occupation("C120")),
                2 => work(&mut game, 0, Space::Lessons, occupation(CARD)),
                _ => work(&mut game, 0, Space::ResourceMarket, Detail::None),
            }
            for (seat, space) in [Space::ClayPit, Space::ReedBank, Space::Fishing]
                .into_iter()
                .enumerate()
            {
                work(&mut game, seat + 1, space, Detail::None);
            }
            if round == 2 {
                work(
                    &mut game,
                    0,
                    Space::MeetingPlace,
                    Detail::PlayMinor {
                        card_id: "B021".into(),
                    },
                );
            } else {
                work(&mut game, 0, Space::Forest, Detail::None);
            }
            work(&mut game, 1, Space::DayLaborer, Detail::None);
            work(&mut game, 2, Space::GrainSeeds, Detail::None);
            if round < 4 {
                work(&mut game, 3, Space::Grove, Detail::None);
            }
        }
        assert!(game.will_harvest_after_work());
        assert_eq!(game.public.active_player, 3);
        assert!(game.public.players[0].supply.wood >= 1);
        assert_eq!(game.public.players[0].supply.grain, 0);
        let reserve = |state: &crate::model::PublicState, card: &str, good| {
            state.card_accumulations[&0]
                .get(card)
                .and_then(|goods| goods.get(&good))
                .copied()
                .unwrap_or(0)
        };
        assert_eq!(reserve(&game.public, "C120", Good::Clay), 8);
        assert_eq!(reserve(&game.public, "B021", Good::Food), 4);
        let action = Action {
            space: Space::Grove,
            detail: Detail::None,
        };
        let mut feeding = vec![FeedingPlan::default(); 4];
        feeding[0].spend_choices.insert(CARD.to_owned(), 0);
        let before = game.public.clone();
        let preview = game.preview_harvest(&action, Some(&feeding)).unwrap();
        assert_eq!(game.public, before);
        assert_eq!(reserve(&preview, "C120", Good::Clay), 7);
        assert_eq!(reserve(&preview, "B021", Good::Food), 3);

        let mut declined = game.clone();
        declined
            .apply_with_harvest_policy(action.clone(), &Exchange(false))
            .unwrap();
        game.apply_with_harvest_policy(action, &Exchange(true))
            .unwrap();
        assert_eq!(game.public.round, 5);
        assert_eq!(declined.public.round, 5);
        assert_eq!(reserve(&declined.public, "C120", Good::Clay), 8);
        assert_eq!(reserve(&declined.public, "B021", Good::Food), 4);
        assert_eq!(reserve(&game.public, "C120", Good::Clay), 7);
        assert_eq!(reserve(&game.public, "B021", Good::Food), 3);
        let paid = &game.public.players[0].supply;
        let control = &declined.public.players[0].supply;
        assert_eq!(paid.wood + 1, control.wood);
        assert_eq!(paid.grain, control.grain + 1);
        assert_eq!(paid.clay, control.clay + 1);
        // Both food gains pay the outstanding meal, rather than remaining in stock.
        assert_eq!(paid.food, 0);
        assert_eq!(control.food, 0);
        assert_eq!(
            game.public.players[0].begging + 2,
            declined.public.players[0].begging
        );
        for branch in [&game, &declined] {
            assert_eq!(
                Game::load_json(&branch.save_json().unwrap()).unwrap().public,
                branch.public
            );
        }
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d155_definition_matches_the_printed_spec_and_contract() {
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
                CardEffect::SpendResource { trigger, options, optional },
            ] => {
                assert_eq!(*trigger, SpendResourceTrigger::HarvestFeeding);
                assert!(
                    *optional,
                    "the printed 換えられる is an owner choice, not a mandate"
                );
                assert_eq!(options.len(), 1, "one printed exchange option");
                let option = &options[0];
                assert_eq!(
                    option.costs,
                    vec![(Good::Wood, ResourceAmount::Fixed(1))],
                    "the printed price is exactly 1 wood"
                );
                assert_eq!(
                    option.gain_goods,
                    vec![
                        (Good::Food, ResourceAmount::Fixed(1)),
                        (Good::Grain, ResourceAmount::Fixed(1)),
                    ],
                    "1 wood buys 1 food and 1 grain"
                );
                assert!(option.gain_animal.is_none(), "no animal is granted");
                assert_eq!(option.gain_points, 0, "no bonus point is granted");
            }
            other => panic!("unexpected D155 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D155 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "黒檀細工職人");
        assert_eq!(spec["identity"]["name_en"], "Ebonist");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(
            spec["bga"]["eligibility"],
            serde_json::json!({"2": "no", "3": "no", "4": "yes"})
        );
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(
            spec["effects"][0]["trigger"], "harvest_feeding"
        );
        assert_eq!(
            spec["effects"][0]["steps"][0]["params"]["give"][0]["good"],
            "wood"
        );
        assert_eq!(
            spec["review"]["unresolved_fields"],
            serde_json::json!([])
        );

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("D155 contract");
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
            vec!["D155-harvest-exchange"],
            "the harvest-exchange case must stay"
        );
    }

    // ---------------- auto-registration / pool ----------------

    #[test]
    fn d155_is_collected_into_the_generated_per_card_registration() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains:
        // exactly one D155 reaches the default registry and the 4-player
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
                .expect("D155 in the per-card collector"),
            card_definition()
        );
        let registry = default_registry();
        let entry = registry
            .get_by_external(CARD)
            .expect("D155 in default registry");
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

    /// A four-player game with D155 in seat 0's played area (the printed
    /// eligibility is 4 players only). The set is padded with inert cards so
    /// `CardSet::validate` and the deal stay deterministic; `wood` seeds
    /// seat 0's stock and `food` covers every family's meals so the feeding
    /// step consumes the same amount in every run.
    fn setup(wood: u32, food: u32) -> Game {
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
        let mut game = Game::with_cards(
            Config {
                players: 4,
                seed: 155,
                additional_action_space_enabled: false,
            },
            CardSet { definitions },
        )
        .expect("4p D155 game setup");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.players[0].played_cards.push(CARD.into());
        for player in &mut game.public.players {
            player.supply.food = food;
        }
        game.public.players[0].supply.wood = wood;
        game
    }

    /// Runs one harvest of `round` for the prepared game. `exchange` puts
    /// D155's single option index into seat 0's `spend_choices` (accept);
    /// without it the owner declines and every other plan field stays at its
    /// default, so the two runs differ only in the printed choice.
    fn run_harvest(mut game: Game, round: u8, exchange: bool) -> Game {
        game.public.round = round;
        let mut feeding = vec![FeedingPlan::default(); 4];
        if exchange {
            feeding[0].spend_choices.insert(CARD.to_owned(), 0);
        }
        let breeding: Vec<BreedingPlan> = game
            .public
            .players
            .iter()
            .map(BreedingPlan::simple)
            .collect();
        game.harvest(&feeding, &breeding)
            .expect("the harvest must complete");
        game
    }

    /// Contract case D155-harvest-exchange: accepting pays exactly 1 wood
    /// and grants 1 food and 1 grain; the declined control run keeps its
    /// supplies. The runs share every other harvest step, so the deltas are
    /// exactly the printed exchange.
    #[test]
    fn d155_exchange_pays_one_wood_for_one_food_and_one_grain() {
        let declined = run_harvest(setup(2, 6), 4, false);
        let accepted = run_harvest(setup(2, 6), 4, true);
        let before = &declined.public.players[0].supply;
        let after = &accepted.public.players[0].supply;
        assert_eq!(before.wood, 2, "the declined run keeps its wood");
        assert_eq!(before.grain, 0, "the declined run gains no grain");
        assert_eq!(after.wood, 1, "exactly 1 wood is paid");
        assert_eq!(after.grain, 1, "1 grain is granted");
        assert_eq!(
            after.food,
            before.food + 1,
            "1 food is granted on top of the identical meal payment"
        );
    }

    /// The window is best-effort: without the 1 wood to pay, the accepted
    /// choice resolves to nothing (no partial payment) and the harvest
    /// still completes.
    #[test]
    fn d155_exchange_without_wood_resolves_to_nothing() {
        let declined = run_harvest(setup(0, 6), 4, false);
        let accepted = run_harvest(setup(0, 6), 4, true);
        let before = &declined.public.players[0].supply;
        let after = &accepted.public.players[0].supply;
        assert_eq!(after.wood, 0, "there is no wood to spend");
        assert_eq!(after.grain, 0, "no wood, no grain");
        assert_eq!(after.food, before.food, "no food is granted either");
    }

    /// Exactly one exchange resolves per harvest even with surplus wood (the
    /// plan carries one option index per card), and the next harvest opens
    /// a fresh window: 「収穫のたび」 means once in EVERY harvest.
    #[test]
    fn d155_exchange_resolves_once_per_harvest_and_reopens_next_harvest() {
        let mut game = run_harvest(setup(5, 6), 4, true);
        assert_eq!(
            game.public.players[0].supply.wood, 4,
            "only one exchange in the round-4 harvest"
        );
        assert_eq!(game.public.players[0].supply.grain, 1);

        game = run_harvest(game, 7, true);
        assert_eq!(
            game.public.players[0].supply.wood, 3,
            "exactly one more exchange in the round-7 harvest"
        );
        assert_eq!(
            game.public.players[0].supply.grain, 2,
            "the per-harvest window reopens"
        );
    }

    #[test]
    fn d155_game_save_and_reload_round_trips() {
        let set = card_set_for_game(4, true);
        assert!(set.definition(CARD).is_some());
        let game = Game::with_cards(
            Config {
                players: 4,
                seed: 155,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("game with cards");
        let before = game.state_hash();
        let saved = game.save_json().expect("save");
        let restored: Game = serde_json::from_str(&saved).expect("deserialize");
        assert_eq!(
            restored.state_hash(),
            before,
            "save/reload preserves state hash"
        );
        assert_eq!(restored.integrity_hash(), game.integrity_hash());
    }
}
