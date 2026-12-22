// A003 ペーパーナイフ (Paper Knife) - per-card definition (Issue #2801, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for A003 ペーパーナイフ (Paper Knife).
///
/// Minor improvement, cost 1 wood, 0 printed points (ledger
/// `data/bga-card-base-ledger.csv` row A003; printed body:
/// 「手札の職業から3枚選び、そこから1枚を無作為に選ぶ。その職業をすぐに
/// 職業コストを払わずに出せる。このカードはあなたの前に置かず、左隣の
/// プレイヤーの手札に入れる。」). On play, three occupations are chosen from
/// the owner's hand, one of the three is picked at random, and that occupation
/// is played immediately WITHOUT paying its occupation cost. The knife itself
/// is never placed in front of the owner: it moves to the left neighbour's
/// hand (spec `post_play.destination = left_neighbor_hand`).
///
/// Implementation rides the shared B003 密造酒 vocabulary
/// (`CardEffect::OnPlayDrawPlayOrPassOccupation`); the handler
/// (`card_events::on_play::handle_moonshine`) already
/// - draws only from the hand's OCCUPATIONS,
/// - REPLACES the drawn occupation's own play cost with the effect's fee
///   (here fee 0 = 「職業コストを払わずに」: the printed cost is never paid),
/// - applies the drawn occupation's own on-play effects, player-count gains
///   and printed points like a normal play, and
/// - passes the knife itself left through
///   `card_zones::handle_post_play_destination`.
///
/// Determinism: the printed draw is random three-then-one-of-three
/// (spec `decision_owner: random`); random-3 then random-1-of-3 is uniformly
/// random over the hand, and the engine substitutes the documented
/// ID-sorted-first policy for it — the same policy B003 pins as
/// 「A003 と同じ方針」 (`handle_moonshine` comment,
/// docs/audit/B003-scenario-coverage-2026-12-20.md,
/// docs/b003-pr730-split-audit.md). The unchosen candidates stay in hand.
///
/// Known shared-vocabulary edge: while the owner is under
/// `PassiveRule::ForbidOccupationPlay`, the shared Auto fallback passes the
/// DRAWN occupation to the left neighbour instead of leaving it in hand
/// (A003 prints no pass clause for the drawn card; the fallback is B003's
/// printed branch, recorded here as the vocabulary-level deviation).
///
/// Spec: data/bga-card-specs/A003.json, test contract:
/// data/bga-card-tests/A003.json. The ledger keeps
/// `implementation_status: not_started` for this wave and the spec JSON must
/// match the ledger (`scripts/validate_bga_card_specs.py`), so the status
/// flip is left to the batch step that owns the ledger CSV.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A003".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![CardEffect::OnPlayDrawPlayOrPassOccupation { food_cost: 0 }],
        post_play: PostPlayDestination::LeftNeighborHand,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_events::{handle_moonshine, DispatchContext, EffectResult, MoonshineDecision};
    use crate::cards::{
        card_set_for_game, CardDefinition, CardEffect, CardKind, CardSet, CardState,
        PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Player, Space};
    use std::collections::{BTreeMap, BTreeSet};

    const CARD: &str = "A003";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A003.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A003.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn a003_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "A003");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 1)]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::LeftNeighborHand);
        match definition.effects.as_slice() {
            [CardEffect::OnPlayDrawPlayOrPassOccupation { food_cost }] => {
                assert_eq!(
                    *food_cost, 0,
                    "the drawn occupation must be played without paying its cost"
                );
            }
            other => panic!("unexpected A003 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A003 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "wood", "amount": 1 }])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "left_neighbor_hand");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "on_play");
        assert_eq!(effect["frequency"], "once_per_play");
        assert_eq!(effect["decision_owner"], "random");
        let step = &effect["steps"][0]["params"];
        assert_eq!(step["kind"], "pick_random_from_hand");
        assert_eq!(step["pool"], "occupation");
        assert_eq!(step["sample_size"], 3);
        assert_eq!(step["then"], "play_free");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("A003 contract");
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
        for required in ["A003-normal", "A003-few-cards"] {
            assert!(contract.contains(&required), "{required} must stay");
        }
    }

    #[test]
    fn a003_is_collected_into_the_game_card_set() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains:
        // the registered game set must therefore contain A003 at every count.
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("A003 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Wood, 1)]);
            assert_eq!(card.post_play, PostPlayDestination::LeftNeighborHand);
        }
    }

    // ---------------- real-engine behaviour ----------------

    /// A scenario occupation whose own printed payout (1 grain) and points (2)
    /// show up when the knife plays it free.
    fn occ(id: &str) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 2,
            effects: vec![CardEffect::OnPlayGain {
                good: Good::Grain,
                amount: 1,
            }],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    fn plain_minor(id: &str) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    /// Seven occupations and seven minor improvements per seat, with the knife
    /// in `a003_seat`'s hand replacing one minor (`CardState::from_hands`
    /// demands the exact 7+7 counts).
    fn engine_hands(players: usize, a003_seat: usize) -> Vec<Vec<String>> {
        let mut hands = vec![Vec::new(); players];
        for (seat, hand) in hands.iter_mut().enumerate() {
            for offset in 0..7 {
                hand.push(format!("A003_SCEN_OCC_{:02}", seat * 7 + offset));
            }
        }
        for (seat, hand) in hands.iter_mut().enumerate() {
            for offset in 0..7 {
                if seat == a003_seat && offset == 0 {
                    hand.push(CARD.to_owned());
                } else {
                    hand.push(format!("A003_SCEN_MIN_{:02}", seat * 7 + offset));
                }
            }
        }
        hands
    }

    fn definition_for(id: &str) -> CardDefinition {
        if id == CARD {
            card_definition()
        } else if id.starts_with("A003_SCEN_OCC") {
            occ(id)
        } else {
            plain_minor(id)
        }
    }

    fn engine_game(players: usize, a003_seat: usize) -> Game {
        let hands = engine_hands(players, a003_seat);
        let mut definitions = Vec::new();
        for hand in &hands {
            for id in hand {
                definitions.push(definition_for(id));
            }
        }
        let set = CardSet { definitions };
        set.validate(players)
            .expect("the A003 scenario set must validate");
        Game::with_cards_and_hands_with_start_player(
            Config {
                players,
                seed: 3,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("the A003 scenario game must be constructible")
    }

    fn play_minor_action() -> Action {
        Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        }
    }

    /// Play the knife from `seat`'s hand through `Space::MeetingPlace`.
    fn play_a003(game: &mut Game, seat: usize) {
        assert_eq!(game.public.active_player, seat);
        game.apply(play_minor_action())
            .expect("A003 must be playable here");
        assert!(!game.has_pending(), "the free play never pauses");
    }

    fn take(game: &mut Game, seat: usize, space: Space) {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("the placement must be legal");
    }

    // Contract A003-normal: a full hand still yields exactly one free
    // occupation play (occupations_sampled 3 / occupation_played 1 /
    // occupation_cost_paid 0), the other candidates stay in hand, the knife's
    // own 1 wood is paid, and the knife travels to the left neighbour.
    #[test]
    fn a003_plays_the_drawn_occupation_free_and_passes_itself_left() {
        let mut game = engine_game(2, 0);
        game.start_round().expect("round 1 must start");
        game.public.players[0].supply.set(Good::Wood, 1);
        let wood_before = game.public.players[0].supply.wood;
        let grain_before = game.public.players[0].supply.grain;
        let hand_len_before = game.cards.hands[0].len();

        play_a003(&mut game, 0);

        let owner = &game.public.players[0];
        assert_eq!(
            owner.supply.wood,
            wood_before - 1,
            "the knife's own 1 wood is paid"
        );
        // The ID-sorted-first hand occupation is played immediately, free, and
        // its own on-play gain and printed points apply like a normal play.
        assert_eq!(owner.played_cards, vec!["A003_SCEN_OCC_00".to_owned()]);
        assert_eq!(owner.supply.grain, grain_before + 1);
        assert_eq!(owner.card_points, 2);
        // The knife never stays in front of the owner; the unchosen candidates
        // (including the other sampled ones) stay in the owner's hand.
        assert!(!game.cards.hands[0].iter().any(|id| id == CARD));
        assert!(game.cards.hands[1].iter().any(|id| id == CARD));
        assert!(game.cards.hands[0]
            .iter()
            .any(|id| id == "A003_SCEN_OCC_01"));
        assert_eq!(game.cards.hands[0].len(), hand_len_before - 2);
        game.validate().expect("state stays valid after the play");
    }

    // The knife costs 1 wood: without it the play itself is refused and
    // nothing moves.
    #[test]
    fn a003_requires_paying_its_own_wood_cost() {
        let mut game = engine_game(2, 0);
        game.start_round().expect("round 1 must start");
        game.public.players[0].supply.set(Good::Wood, 0);
        let hand_before = game.cards.hands[0].clone();

        assert!(
            game.apply(play_minor_action()).is_err(),
            "without 1 wood the knife cannot be played"
        );
        assert!(game.public.players[0].played_cards.is_empty());
        assert_eq!(game.cards.hands[0], hand_before);
    }

    // B003 密造酒 passes itself left from the last seat, wrapping to seat 0;
    // the knife shares the same post-play destination.
    #[test]
    fn a003_passes_left_from_the_last_seat_wrapping_to_seat_zero() {
        let mut game = engine_game(4, 3);
        game.start_round().expect("round 1 must start");
        game.public.players[3].supply.set(Good::Wood, 1);
        let wood_before = game.public.players[3].supply.wood;

        take(&mut game, 0, Space::Forest);
        take(&mut game, 1, Space::ReedBank);
        take(&mut game, 2, Space::DayLaborer);
        play_a003(&mut game, 3);

        // Seat 3 holds the last group of sorted occupations (21..27), so the
        // deterministic draw is 21 and the free play applies its payout.
        let owner = &game.public.players[3];
        assert_eq!(owner.supply.wood, wood_before - 1);
        assert_eq!(owner.played_cards, vec!["A003_SCEN_OCC_21".to_owned()]);
        assert!(!game.cards.hands[3].iter().any(|id| id == CARD));
        assert!(game.cards.hands[0].iter().any(|id| id == CARD));
        game.validate()
            .expect("state stays valid after the wrapped play");
    }

    // ---------------- handler-level contract edges ----------------

    /// Drive the shared draw handler with an explicit Auto decision and a
    /// `CardState` whose hands really exist for `num_players` seats.
    fn resolve(
        set: &CardSet,
        cards: &mut CardState,
        player: &mut Player,
        num_players: usize,
    ) -> Result<EffectResult, String> {
        let seat = player.id;
        let mut card_accumulations = BTreeMap::new();
        let mut improvement_market = Vec::new();
        let mut delayed_well = BTreeMap::new();
        let used_spaces = BTreeSet::new();
        let mut event_budget = 64u32;
        let mut card_uses = BTreeMap::new();
        let mut card_uses_game = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        handle_moonshine(
            &mut DispatchContext {
                card_set: set,
                player,
                card_accumulations: &mut card_accumulations,
                cards,
                improvement_market: &mut improvement_market,
                delayed_well: &mut delayed_well,
                round: 1,
                start_player: 0,
                used_spaces: &used_spaces,
                accumulations: None,
                well_food_schedule: None,
                animal_accumulations: None,
                event_budget: &mut event_budget,
                card_uses: &mut card_uses,
                card_uses_game: &mut card_uses_game,
                card_use_limits: &card_use_limits,
                pending: &mut pending,
                actor: seat,
                card_owner: seat,
                beneficiary: seat,
                pause_permitted: false,
                previous_accumulations: None,
                previous_animal_accumulations: None,
                worker_ordinal: 1,
                animal_accumulations_mut: None,
                space_extra_goods: None,
                player_count: 2,
            },
            0,
            num_players,
            MoonshineDecision::Auto,
        )
    }

    /// One hand holding `occupations` for the actor and nothing for the others.
    fn state(occupations: &[&str], num_players: usize, actor: usize) -> CardState {
        let mut hands = vec![Vec::new(); num_players];
        hands[actor] = occupations.iter().map(|id| (*id).to_owned()).collect();
        CardState {
            hands,
            ..Default::default()
        }
    }

    // Contract A003-few-cards: a two-occupation hand is sampled in full and
    // still yields one free play; the other candidate stays in hand.
    #[test]
    fn a003_few_cards_contract_plays_one_of_the_two_hand_occupations_free() {
        let defs = vec![occ("A003_SCEN_OCC_B"), occ("A003_SCEN_OCC_A")];
        let set = CardSet { definitions: defs };
        let mut cards = state(&["A003_SCEN_OCC_A", "A003_SCEN_OCC_B"], 2, 0);
        let mut player = Player::new(0, 0);
        player.supply.set(Good::Food, 3);

        let outcome = resolve(&set, &mut cards, &mut player, 2);

        assert_eq!(outcome, Ok(EffectResult::Resolved));
        // The ID-sorted-first candidate is played and the fee 0 pays nothing.
        assert_eq!(player.played_cards, vec!["A003_SCEN_OCC_A".to_owned()]);
        assert_eq!(player.supply.food, 3, "occupation_cost_paid must be 0");
        assert_eq!(player.card_points, 2);
        assert_eq!(cards.hands[0], vec!["A003_SCEN_OCC_B".to_owned()]);
        assert!(cards.hands[1].is_empty());
    }

    #[test]
    fn a003_without_hand_occupations_draws_nothing() {
        let set = CardSet {
            definitions: vec![],
        };
        let mut cards = state(&[], 2, 0);
        let mut player = Player::new(0, 0);
        player.supply.set(Good::Food, 3);

        let outcome = resolve(&set, &mut cards, &mut player, 2);

        assert_eq!(outcome, Ok(EffectResult::Resolved));
        assert!(player.played_cards.is_empty());
        assert_eq!(player.supply.food, 3);
        assert!(cards.hands.iter().all(|hand| hand.is_empty()));
    }

    #[test]
    fn a003_draw_never_takes_a_minor_improvement_from_the_hand() {
        let set = CardSet {
            definitions: vec![plain_minor("A003_SCEN_MIN_X"), occ("A003_SCEN_OCC_A")],
        };
        let mut cards = state(&["A003_SCEN_MIN_X", "A003_SCEN_OCC_A"], 2, 0);
        let mut player = Player::new(0, 0);
        player.supply.set(Good::Food, 3);

        let outcome = resolve(&set, &mut cards, &mut player, 2);

        assert_eq!(outcome, Ok(EffectResult::Resolved));
        assert_eq!(player.played_cards, vec!["A003_SCEN_OCC_A".to_owned()]);
        assert_eq!(cards.hands[0], vec!["A003_SCEN_MIN_X".to_owned()]);
    }
}
