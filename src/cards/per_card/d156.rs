// D156 小売業者 (Retail Dealer) - per-card definition (Issue #3256).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed body (data/bga-card-base-ledger.csv row D156 `card_text`, the
// authoritative transcription the Issue names):
//   小麦3と食料3をこのカードの上に置く。アクションスペース「資材市場」を
//   使用するたび、このカードから小麦1と食料1を得る。
// On play, place 3 wheat (grain) and 3 food on this card. Each time the
// 「資材市場」 (Resource Market) action space is used, take 1 grain and 1
// food from this card into the owner's supply; nothing remains after the
// third use, so further Resource Market placements pay nothing.
//
// Identity (ledger row + data/bga-card-specs/D156.json): occupation, no
// printed play cost (`play.cost` is `[]`), no prerequisite
// (`play.prerequisites` is `[]`), 0 printed points, `post_play =
// played_area`. The 2016 Consul Dirigens eligibility rule (D-deck numbers
// 148-168) makes D156 a 4-player-only card (ledger eligible_2/3/4 =
// no/no/yes), recorded through the ledger exactly like the D158 precedent,
// not as a card prerequisite.
//
// Both printed halves are exactly the established counter-card vocabulary
// (the B048/B055/C120/D118 shape on `PublicState::card_accumulations`):
//   - `OnPlayPlaceOnCard { good, amount }` adds the two counters from the
//     general supply at play time. The owner's supply stays untouched:
//     official Lookout 2016 appendix §5 (recorded in the spec's
//     references) — goods placed on a card come from the general supply
//     and are not in the personal supply until taken.
//   - `AfterWorkerGainFromCard { space: ResourceMarket, good, amount: 1 }`
//     moves one counter to the acting owner on every Resource Market
//     placement. The scan resolves only the actor's own played cards, so
//     the take is owner-only, and it takes at most what remains — the
//     card is dry after the third use (the printed 上限).
// The 資材市場 space is `Space::ResourceMarket`, the same reading A163
// 熟練建築家 records for the identical printed space name.
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`, which `verified_band_a_cards()` chains
// (D156 is neither a C-deck id nor one of that chain's documented exact-id
// exclusions), so the definition reaches the default registry and the
// 4-player deal pool exactly once. D156 was never listed in a band file,
// and this change adds none (band files are outside this Issue's scope).
//
// Spec: data/bga-card-specs/D156.json; contract:
// data/bga-card-tests/D156.json (cases D156-initial-setup,
// D156-building-materials-gain, D156-depleted-no-gain, and
// D156-other-space-no-gain — all covered by the tests below).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::{Good, Space};

/// Returns the CardDefinition for D156 小売業者 (Retail Dealer).
///
/// Occupation, no cost, no prerequisite, 0 printed points, played area. On
/// play 3 grain and 3 food are placed on the card from the general supply;
/// each Resource Market use by the owner takes 1 grain and 1 food from the
/// card into their supply.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D156".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayPlaceOnCard {
                good: Good::Grain,
                amount: 3,
            },
            CardEffect::OnPlayPlaceOnCard {
                good: Good::Food,
                amount: 3,
            },
            CardEffect::AfterWorkerGainFromCard {
                space: Space::ResourceMarket,
                good: Good::Grain,
                amount: 1,
            },
            CardEffect::AfterWorkerGainFromCard {
                space: Space::ResourceMarket,
                good: Good::Food,
                amount: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_events::{
        dispatch_after_worker_with_accumulations, dispatch_play_with_accumulations,
    };
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, default_registry, verified_band_a_cards,
        verified_band_d_cards, CardEffect, CardKind, CardSet, PostPlayDestination,
    };
    use crate::model::{Config, Game, Good, Player, Space};
    use crate::pending::PendingDecision;
    use std::collections::BTreeMap;

    const CARD: &str = "D156";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D156.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D156.json"
    ));

    #[test]
    fn d156_real_market_grain_receipts_notify_c120_and_b021_until_depleted() {
        use crate::engine::{Action, Detail};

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
        let occupation = |id: &str| Detail::PlayOccupation { card_id: id.into() };
        for round in 1..=6 {
            assert_eq!(game.public.round, round);
            let before = game.public.players[0].supply.clone();
            match round {
                1 => work(&mut game, 0, Space::Lessons, occupation("C120")),
                2 => work(&mut game, 0, Space::Lessons, occupation(CARD)),
                _ => {
                    work(&mut game, 0, Space::ResourceMarket, Detail::None);
                    let received = u32::from(round <= 5);
                    let used = u32::from((round - 2).min(3));
                    let supply = &game.public.players[0].supply;
                    assert_eq!(supply.grain, before.grain + received);
                    assert_eq!(supply.clay, before.clay + received);
                    assert_eq!(supply.food, before.food + 1 + 2 * received);
                    assert_eq!(supply.reed, before.reed + 1);
                    assert_eq!(supply.stone, before.stone + 1);
                    let reserve = |card: &str, good| {
                        game.public.card_accumulations[&0]
                            .get(card)
                            .and_then(|goods| goods.get(&good))
                            .copied()
                            .unwrap_or(0)
                    };
                    assert_eq!(reserve(CARD, Good::Grain), 3 - used);
                    assert_eq!(reserve(CARD, Good::Food), 3 - used);
                    assert_eq!(reserve("C120", Good::Clay), 8 - used);
                    assert_eq!(reserve("B021", Good::Food), 4 - used);
                    assert_eq!(
                        Game::load_json(&game.save_json().unwrap()).unwrap().public,
                        game.public
                    );
                }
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
            for (seat, space) in [Space::DayLaborer, Space::GrainSeeds, Space::Grove]
                .into_iter()
                .enumerate()
            {
                work(&mut game, seat + 1, space, Detail::None);
            }
        }
    }

    #[test]
    fn d156_real_saved_depleted_reserve_must_match_replay() {
        use crate::engine::{Action, Detail};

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
        let occupation = |id: &str| Detail::PlayOccupation { card_id: id.into() };
        for round in 1..=6 {
            assert_eq!(game.public.round, round);
            let before = game.public.players[0].supply.clone();
            match round {
                1 => work(&mut game, 0, Space::Lessons, occupation("C120")),
                2 => work(&mut game, 0, Space::Lessons, occupation(CARD)),
                _ => {
                    work(&mut game, 0, Space::ResourceMarket, Detail::None);
                    let received = u32::from(round <= 5);
                    let used = u32::from((round - 2).min(3));
                    let supply = &game.public.players[0].supply;
                    assert_eq!(supply.grain, before.grain + received);
                    assert_eq!(supply.clay, before.clay + received);
                    assert_eq!(supply.food, before.food + 1 + 2 * received);
                    assert_eq!(supply.reed, before.reed + 1);
                    assert_eq!(supply.stone, before.stone + 1);
                    let reserve = |card: &str, good| {
                        game.public.card_accumulations[&0]
                            .get(card)
                            .and_then(|goods| goods.get(&good))
                            .copied()
                            .unwrap_or(0)
                    };
                    assert_eq!(reserve(CARD, Good::Grain), 3 - used);
                    assert_eq!(reserve(CARD, Good::Food), 3 - used);
                    assert_eq!(reserve("C120", Good::Clay), 8 - used);
                    assert_eq!(reserve("B021", Good::Food), 4 - used);
                    if round == 5 {
                        // A legitimate empty card must not regain tokens on
                        // a restamped save; the next Market pays no D156 reward.
                        let mut forged = game.clone();
                        let reserve = forged
                            .public
                            .card_accumulations
                            .entry(0)
                            .or_default()
                            .entry(CARD.to_owned())
                            .or_default();
                        reserve.insert(Good::Grain, 1);
                        reserve.insert(Good::Food, 1);
                        assert_eq!(forged.state_hash(), game.state_hash());
                        let err = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
                        assert!(err.contains("saved D156 reserve"), "{err}");
                    }
                    assert_eq!(
                        Game::load_json(&game.save_json().unwrap()).unwrap().public,
                        game.public
                    );
                }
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
            for (seat, space) in [Space::DayLaborer, Space::GrainSeeds, Space::Grove]
                .into_iter()
                .enumerate()
            {
                work(&mut game, seat + 1, space, Detail::None);
            }
        }
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d156_definition_matches_the_printed_card_and_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![], "the occupation is free to play");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::OnPlayPlaceOnCard {
                    good: Good::Grain,
                    amount: 3,
                },
                CardEffect::OnPlayPlaceOnCard {
                    good: Good::Food,
                    amount: 3,
                },
                CardEffect::AfterWorkerGainFromCard {
                    space: Space::ResourceMarket,
                    good: Good::Grain,
                    amount: 1,
                },
                CardEffect::AfterWorkerGainFromCard {
                    space: Space::ResourceMarket,
                    good: Good::Food,
                    amount: 1,
                },
            ],
            "place 3 wheat + 3 food on play; take 1 + 1 per Resource Market use"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D156 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "小売業者");
        assert_eq!(spec["identity"]["name_en"], "Retail Dealer");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["bga"]["eligibility"]["2"], "no");
        assert_eq!(spec["bga"]["eligibility"]["3"], "no");
        assert_eq!(spec["bga"]["eligibility"]["4"], "yes");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["implementation_status"], "tested");
        assert_eq!(
            spec["review"]["unresolved_fields"],
            serde_json::json!([]),
            "no printed part is held open: both halves are the counter vocabulary"
        );

        // Spec effect 0: the on-play placement of the printed 3 grain + 3 food
        // from the general supply onto the card.
        let on_play = &spec["effects"][0];
        assert_eq!(on_play["trigger"], "on_play");
        assert_eq!(on_play["optional"], false);
        assert_eq!(on_play["frequency"], "once_per_play");
        assert_eq!(on_play["steps"][0]["operation"], "other");
        assert_eq!(on_play["steps"][0]["params"]["kind"], "place_grain_on_card");
        assert_eq!(on_play["steps"][0]["params"]["amount"], 3);
        assert_eq!(on_play["steps"][1]["operation"], "other");
        assert_eq!(on_play["steps"][1]["params"]["kind"], "place_food_on_card");
        assert_eq!(on_play["steps"][1]["params"]["amount"], 3);

        // Spec effect 1: the per-use take of 1 grain + 1 food from the card.
        let per_use = &spec["effects"][1];
        assert_eq!(per_use["trigger"], "after_worker_space");
        assert_eq!(per_use["conditions"][0]["predicate"], "worker_space_used");
        assert_eq!(
            per_use["conditions"][0]["params"]["spaces"],
            serde_json::json!(["resource_market"])
        );
        assert_eq!(per_use["steps"][0]["params"]["good"], "grain");
        assert_eq!(per_use["steps"][0]["params"]["amount"], 1);
        assert_eq!(per_use["steps"][0]["params"]["source"], "card");
        assert_eq!(per_use["steps"][1]["params"]["good"], "food");
        assert_eq!(per_use["steps"][1]["params"]["amount"], 1);
        assert_eq!(per_use["steps"][1]["params"]["source"], "card");

        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("D156 contract");
        let cases: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec test case ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(cases, spec_ids, "spec ids must match the contract");
        assert_eq!(
            cases,
            vec![
                "D156-initial-setup",
                "D156-building-materials-gain",
                "D156-depleted-no-gain",
                "D156-other-space-no-gain",
            ],
            "every printed contract case stays recorded"
        );
    }

    // ---------------- auto-collection / registration ----------------

    #[test]
    fn d156_is_collected_and_registered_once_in_the_deal_pools() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains:
        // exactly one D156 reaches the default registry and the deal pools.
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
                .expect("D156 in the per-card collector"),
            card_definition()
        );
        assert_eq!(
            verified_band_a_cards()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "the band-A per-card chain carries D156 exactly once"
        );
        assert!(
            !verified_band_d_cards().iter().any(|card| card.id == CARD),
            "no band-D literal duplicates this definition site"
        );

        let registry = default_registry();
        let entry = registry
            .get_by_external(CARD)
            .expect("D156 in the default registry");
        use crate::card_pool::Eligibility;
        assert_eq!(entry.review.eligible_at_2, Eligibility::No);
        assert_eq!(entry.review.eligible_at_3, Eligibility::No);
        assert_eq!(entry.review.eligible_at_4, Eligibility::Yes);
        assert_eq!(
            entry.to_card_definition(),
            card_definition(),
            "the registry keeps the printed definition"
        );
        assert!(
            card_set_for_game(2, true).definition(CARD).is_none(),
            "the 2016 eligibility rule keeps D156 out of the 2-player pool"
        );
        assert!(
            card_set_for_game(3, true).definition(CARD).is_none(),
            "the 2016 eligibility rule keeps D156 out of the 3-player pool"
        );
        let four_player_set = card_set_for_game(4, true);
        let card = four_player_set
            .definition(CARD)
            .unwrap_or_else(|| panic!("D156 must join the 4-player pool"));
        assert_eq!(card.kind, CardKind::Occupation);
        assert_eq!(card.cost, vec![]);
        assert_eq!(card.points, 0);
        assert_eq!(card.effects, card_definition().effects);
    }

    // ---------------- play path / effects ----------------

    /// Two-seat dispatch fixture mirroring the counter-card tests: seat 0 owns
    /// a played D156, and the production play/after-worker dispatchers run
    /// against a real `card_accumulations` ledger.
    struct Harness {
        cards: crate::cards::CardState,
        players: Vec<Player>,
        accumulations: BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
        budget: u32,
        uses: BTreeMap<String, u32>,
        uses_game: BTreeMap<String, u32>,
    }

    fn harness() -> Harness {
        let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
        players[0].played_cards = vec![CARD.to_owned()];
        Harness {
            cards: crate::cards::CardState::default(),
            players,
            accumulations: BTreeMap::new(),
            budget: 100,
            uses: BTreeMap::new(),
            uses_game: BTreeMap::new(),
        }
    }

    fn set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    impl Harness {
        /// On-play the card the way dispatch_play does (Before + after-play scan).
        fn play_card(&mut self) {
            let mut market: Vec<crate::model::Improvement> = vec![];
            let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
            let mut pending: Option<PendingDecision> = None;
            dispatch_play_with_accumulations(
                &set(),
                0,
                CARD,
                0,
                &mut self.cards,
                &mut self.players,
                &mut self.accumulations,
                &mut market,
                &mut delayed_well,
                1,
                &std::collections::BTreeSet::new(),
                &mut self.budget,
                &mut self.uses,
                &BTreeMap::new(),
                &mut pending,
                false,
            )
            .unwrap();
        }

        /// Run one worker action for `actor` through the production dispatcher.
        /// `resolve_phase` walks only the actor's own played cards, so
        /// dispatching as seat 1 exercises the owner-only boundary.
        fn worker_action_as(&mut self, actor: usize, space: Space) {
            let mut market: Vec<crate::model::Improvement> = vec![];
            let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
            let mut pending: Option<PendingDecision> = None;
            let mut accumulations: BTreeMap<Space, u32> = BTreeMap::new();
            let animal_accumulations: BTreeMap<Space, u32> = BTreeMap::new();
            let mut well_food_schedule: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
            dispatch_after_worker_with_accumulations(
                &set(),
                actor,
                space,
                None,
                &mut self.cards,
                &mut self.players,
                &mut self.accumulations,
                &mut market,
                &mut delayed_well,
                5,
                0,
                &std::collections::BTreeSet::new(),
                &mut accumulations,
                &animal_accumulations,
                &mut self.budget,
                &mut self.uses,
                &mut self.uses_game,
                &BTreeMap::new(),
                &mut pending,
                false,
                &mut well_food_schedule,
            )
            .unwrap();
        }

        fn counter(&self, good: Good) -> u32 {
            self.accumulations
                .get(&0)
                .and_then(|cards| cards.get(CARD))
                .and_then(|goods| goods.get(&good))
                .copied()
                .unwrap_or(0)
        }
    }

    /// D156-initial-setup: on play the card holds 3 grain + 3 food and the
    /// owner's supply is untouched (the goods come from the general supply).
    #[test]
    fn d156_playing_places_three_grain_and_three_food_on_the_card() {
        let mut h = harness();
        let grain_before = h.players[0].supply.grain;
        let food_before = h.players[0].supply.food;
        h.play_card();
        assert_eq!(h.counter(Good::Grain), 3, "3 wheat on the card");
        assert_eq!(h.counter(Good::Food), 3, "3 food on the card");
        assert_eq!(
            h.players[0].supply.grain, grain_before,
            "the wheat comes from the general supply, not the owner"
        );
        assert_eq!(
            h.players[0].supply.food, food_before,
            "the food comes from the general supply, not the owner"
        );
    }

    /// D156-building-materials-gain + D156-depleted-no-gain: every Resource
    /// Market use moves 1 grain + 1 food from the card to the owner; after the
    /// third use the card is dry and pays nothing further.
    #[test]
    fn d156_resource_market_use_moves_one_grain_and_one_food_to_the_owner() {
        let mut h = harness();
        h.play_card();
        let grain_before = h.players[0].supply.grain;
        let food_before = h.players[0].supply.food;

        h.worker_action_as(0, Space::ResourceMarket);
        assert_eq!(h.counter(Good::Grain), 2, "one wheat leaves the card");
        assert_eq!(h.counter(Good::Food), 2, "one food leaves the card");
        assert_eq!(h.players[0].supply.grain, grain_before + 1);
        assert_eq!(h.players[0].supply.food, food_before + 1);

        // The second and third uses drain the card completely.
        h.worker_action_as(0, Space::ResourceMarket);
        h.worker_action_as(0, Space::ResourceMarket);
        assert_eq!(h.counter(Good::Grain), 0, "the wheat ran out");
        assert_eq!(h.counter(Good::Food), 0, "the food ran out");
        assert_eq!(h.players[0].supply.grain, grain_before + 3);
        assert_eq!(h.players[0].supply.food, food_before + 3);

        // Depleted: further Resource Market uses grant nothing.
        h.worker_action_as(0, Space::ResourceMarket);
        assert_eq!(
            h.players[0].supply.grain,
            grain_before + 3,
            "a depleted card pays no further wheat"
        );
        assert_eq!(
            h.players[0].supply.food,
            food_before + 3,
            "a depleted card pays no further food"
        );
    }

    /// D156-other-space-no-gain: a non-Resource-Market use and another seat's
    /// Resource Market use never drain the owner's card.
    #[test]
    fn d156_other_space_use_and_other_players_use_move_nothing() {
        let mut h = harness();
        h.play_card();
        let grain_before = h.players[0].supply.grain;
        let food_before = h.players[0].supply.food;

        h.worker_action_as(0, Space::DayLaborer);
        assert_eq!(
            h.counter(Good::Grain),
            3,
            "a non-trigger space drains nothing"
        );
        assert_eq!(h.counter(Good::Food), 3);
        assert_eq!(h.players[0].supply.grain, grain_before);
        assert_eq!(h.players[0].supply.food, food_before);

        h.worker_action_as(1, Space::ResourceMarket);
        assert_eq!(
            h.counter(Good::Grain),
            3,
            "another seat's Resource Market use never drains the owner's card"
        );
        assert_eq!(h.counter(Good::Food), 3);
        assert_eq!(h.players[0].supply.grain, grain_before);
        assert_eq!(h.players[0].supply.food, food_before);
        assert_eq!(h.players[1].supply.grain, 0, "the other seat gains nothing");
        assert_eq!(h.players[1].supply.food, 0);
    }

    /// A two-player game whose seat 0 holds D156 plus a full 7-occupation /
    /// 7-minor hand, so the card is played through the real Lessons action
    /// (the D096 production-path fixture shape).
    fn game_with_d156_in_hand() -> Game {
        let mut set = crate::cards::verified_basic_card_set(2).expect("verified 2-player set");
        assert!(
            set.definition(CARD).is_none(),
            "the basic preset must not already carry D156"
        );
        set.definitions.push(card_definition());
        let mut hand0: Vec<String> = vec![CARD.to_owned()];
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand0.len() < 7 && card.id != CARD {
                hand0.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement && hand0.len() < 14 {
                hand0.push(card.id.clone());
            }
        }
        let mut hand1: Vec<String> = Vec::new();
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement
                && hand1.len() < 7
                && !hand0.contains(&card.id)
            {
                hand1.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand1.len() < 14 && !hand0.contains(&card.id) {
                hand1.push(card.id.clone());
            }
        }
        assert_eq!(hand0.len(), 14, "seat 0 needs a full hand");
        assert_eq!(hand1.len(), 14, "seat 1 needs a full hand");

        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3256,
                additional_action_space_enabled: false,
            },
            set,
            vec![hand0, hand1],
            0,
        )
        .expect("D156 scenario game setup")
    }

    #[test]
    fn d156_lessons_play_places_the_goods_through_the_engine() {
        use crate::engine::{Action, Detail};
        let mut game = game_with_d156_in_hand();
        let before_grain = game.public.players[0].supply.grain;
        let before_food = game.public.players[0].supply.food;

        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.to_owned(),
            },
        })
        .expect("playing D156 at Lessons should succeed");

        let owner = &game.public.players[0];
        assert!(
            owner.played_cards.iter().any(|id| id == CARD),
            "D156 stays in the played area"
        );
        assert_eq!(
            owner.supply.grain, before_grain,
            "the wheat is on the card, not in the owner's supply"
        );
        assert_eq!(
            owner.supply.food, before_food,
            "the food is on the card, not in the owner's supply"
        );
        let card = &game.public.card_accumulations[&0][CARD];
        assert_eq!(card.get(&Good::Grain), Some(&3), "3 wheat on the card");
        assert_eq!(card.get(&Good::Food), Some(&3), "3 food on the card");
    }
}
