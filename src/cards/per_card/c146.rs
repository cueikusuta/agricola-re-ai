// C146 工房の助手 (Workshop Assistant) - per-card definition (Issue #3721).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Identity (data/bga-card-specs/C146.json; ledger
// `data/bga-card-base-ledger.csv` row C146): occupation, no cost, no
// prerequisites, 0 printed points, played_area. Eligible at 3 and 4
// players only (spec bga.eligibility 2:no, 3:yes, 4:yes), carried by a
// trailing MinimumPlayers(3) prerequisite effect (the C131/C156 pattern).
//
// Printed text (ledger `card_text`, paraphrased): on play, place on each
// of your improvements a pair of two different building resources, a
// different pair for every improvement; each time another player
// renovates, you may move one placed pair into your supply.
//
// Mechanism:
// - `OnPlayPlaceResourcePairsOnImprovements`: `dispatch_play`'s dedicated
//   scan stamps a `PendingKind::PlaceResourcePairsOnCard` decision (the
//   E167 precedent); the placement count is
//   `min(6, improvement_count_in_front(...))` because only six distinct
//   pairs of two different building resources exist
//   (`cards::C146_RESOURCE_PAIRS`). Resolution records the chosen pairs
//   from the general supply (no supply deduction: the official appendix
//   places them from the common stock) in
//   `PublicState::card_storage.pairs`. The generic phase scan never fires
//   this effect (`effect_condition_holds` stays dormant, E167 precedent).
// - `AfterOtherPlayerRenovationClaimPlacedPair`: after the acting
//   player's own clay-construction scans, the renovation dispatch offers
//   the owner (another seat) an optional
//   `PendingKind::ClaimPlacedResourcePair` decision; claiming moves one
//   stored pair into the owner's supply and consumes no card use. The
//   headless one-shot path declines (the A037 precedent).
//
// Sources (own words; details in spec bga.references): official Lookout
// appendix (general-supply source for the placed resources), the
// non-official Compendium v4.1 entry, and the non-official open-agricola
// implementation (six fixed pairs, owner-chosen placement counting
// played minors, optional uncounted retrieval). BGA itself has C146
// disabled, so the placement-count and choice-owner details rest on the
// non-official implementation only; they stay recorded in the spec's
// `review.unresolved_fields` and the spec status stays
// `needs_resolution`.
//
// Spec: data/bga-card-specs/C146.json; contract:
// data/bga-card-tests/C146.json.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};

/// Returns the CardDefinition for C146 工房の助手 (Workshop Assistant).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C146".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            },
            CardEffect::OnPlayPlaceResourcePairsOnImprovements,
            CardEffect::AfterOtherPlayerRenovationClaimPlacedPair,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, verified_band_c_cards, CardEffect,
        CardKind, CardRequirement, PostPlayDestination, C146_RESOURCE_PAIRS,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, House, Improvement, Player, RoundCard, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};
    use crate::registry::build_default_registry;

    const CARD: &str = "C146";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C146.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C146.json"
    ));

    /// A players-count game with C146 in seat 0's hand and fixed
    /// 7 occupations + 7 minor improvements per seat (the C156 fixture).
    pub(crate) fn c146_game(players: usize) -> Game {
        let set = card_set_for_game(players, true);
        assert!(
            set.definition(CARD).is_some(),
            "C146 must be in the {players}-player deal pool"
        );
        let mut hands: Vec<Vec<String>> = vec![vec![]; players];
        hands[0].push(CARD.to_owned());
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut deck: Vec<String> = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != CARD)
                .map(|card| card.id.clone())
                .collect();
            deck.sort();
            let mut deck = deck.into_iter();
            for hand in hands.iter_mut() {
                let fixed = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(deck.by_ref().take(7 - fixed));
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players,
                seed: 3721,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .expect("C146 game setup")
    }

    /// Hand `imp` to seat 0 straight from the improvement market.
    pub(crate) fn give_improvement(game: &mut Game, imp: Improvement) {
        game.public.improvement_market.retain(|i| *i != imp);
        game.public.players[0].improvements.push(imp);
    }

    fn play_c146_with_decisions(game: &mut Game) -> Transition {
        game.apply_with_decisions(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.to_owned(),
            },
        })
        .expect("playing C146 succeeds")
    }

    pub(crate) fn stored_pairs(game: &Game) -> Vec<(Good, Good)> {
        game.public
            .card_storage(0, CARD)
            .map(|storage| storage.pairs.clone())
            .unwrap_or_default()
    }

    fn assert_supply_eq(actual: &crate::model::Supply, expected: &crate::model::Supply) {
        assert_eq!(
            actual, expected,
            "supplies differ: actual {actual:?}, expected {expected:?}"
        );
    }

    #[test]
    fn c146_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "no occupation cost");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3)
                },
                CardEffect::OnPlayPlaceResourcePairsOnImprovements,
                CardEffect::AfterOtherPlayerRenovationClaimPlacedPair,
            ]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C146 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "工房の助手");
        assert_eq!(spec["identity"]["name_en"], "Workshop Assistant");
        assert!(spec["play"]["cost"].as_array().expect("empty cost").is_empty());
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["bga"]["eligibility"]["2"], "no");
        assert_eq!(spec["bga"]["eligibility"]["3"], "yes");
        assert_eq!(spec["bga"]["eligibility"]["4"], "yes");
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let on_play = &spec["effects"][0];
        assert_eq!(on_play["trigger"], "on_play");
        assert_eq!(on_play["optional"], serde_json::json!(false));
        assert_eq!(on_play["frequency"], "once_per_play");
        assert_eq!(on_play["decision_owner"], "owner");
        assert_eq!(on_play["steps"][0]["params"]["pair_size"], 2);
        assert_eq!(
            on_play["steps"][0]["params"]["building_resources_only"],
            serde_json::json!(true)
        );
        assert_eq!(
            on_play["steps"][0]["params"]["distinct_goods_within_pair"],
            serde_json::json!(true)
        );
        assert_eq!(
            on_play["steps"][0]["params"]["unique_pair_per_improvement"],
            serde_json::json!(true)
        );
        let claim = &spec["effects"][1];
        assert_eq!(claim["trigger"], "after_renovation");
        assert_eq!(claim["optional"], serde_json::json!(true));
        assert_eq!(claim["frequency"], "every_use");
        assert_eq!(claim["decision_owner"], "owner");
        assert_eq!(claim["conditions"][0]["predicate"], "other_player_only");
        assert_eq!(claim["steps"][0]["params"]["pairs"], 1);
        // The searches could not confirm the open-agricola-only details
        // against an official or BGA source (BGA has the card disabled),
        // so the spec honestly stays needs_resolution with the open
        // points recorded, even though the card is implemented.
        assert_eq!(spec["review"]["status"], "needs_resolution");
        assert_eq!(spec["review"]["implementation_status"], "in_progress");
        assert_eq!(
            spec["review"]["unresolved_fields"]
                .as_array()
                .expect("unresolved fields")
                .len(),
            3
        );
        assert_eq!(
            spec["review"]["test_case_ids"],
            serde_json::json!(["C146-pairs-placed", "C146-claim-pair", "C146-modeling-pending"])
        );

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("C146 contract JSON");
        let case_ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(
            case_ids,
            vec!["C146-pairs-placed", "C146-claim-pair", "C146-modeling-pending"]
        );
    }

    #[test]
    fn c146_is_collected_exactly_once_and_eligible_only_at_three_or_four_players() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "auto-collected by build.rs from src/cards/per_card/c146.rs"
        );
        assert_eq!(
            verified_band_c_cards()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "chained into verified_band_c_cards exactly once"
        );
        let registry = build_default_registry().expect("default registry must build");
        assert!(
            registry.card_id(CARD).is_some(),
            "present in the default registry"
        );
        assert!(
            card_set_for_game(3, true).definition(CARD).is_some(),
            "dealt at 3 players"
        );
        assert!(
            card_set_for_game(4, true).definition(CARD).is_some(),
            "dealt at 4 players"
        );
        assert!(
            card_set_for_game(2, true).definition(CARD).is_none(),
            "not dealt at 2 players"
        );

        // MinimumPlayers(3) is carried on the definition as the eligibility
        // marker; the engine gates eligibility through the deal pool.
        let set = card_set_for_game(3, true);
        let player = Player::new(0, 2);
        assert!(can_play(&set, &card_definition(), &player, 1, 0));
    }

    /// Contract `C146-pairs-placed`: with one major improvement and one
    /// played minor improvement in front of the owner, playing C146
    /// pauses for exactly two distinct candidate pairs, and resolving
    /// records them on the card from the general supply (the owner's
    /// supply is not deducted).
    #[test]
    fn c146_on_play_places_one_distinct_pair_per_improvement_in_front() {
        let mut game = c146_game(3);
        give_improvement(&mut game, Improvement::Fireplace2);
        // Move an inert minor improvement (no effects beyond player-count
        // prerequisites in the 3-player projection) into seat 0's played
        // area: it counts as an improvement in front of the owner, so the
        // placement count is 2 (one major + one played minor).
        let inert_minor = game
            .card_set
            .definitions
            .iter()
            .find(|def| {
                def.kind == CardKind::MinorImprovement
                    && def.effects
                        .iter()
                        .all(|e| matches!(e, CardEffect::Prerequisite { .. }))
            })
            .expect("catalogue holds an inert minor improvement")
            .id
            .clone();
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != &inert_minor);
        }
        game.cards.undealt.retain(|id| id != &inert_minor);
        game.public.players[0].played_cards.push(inert_minor);
        let supply_before = game.public.players[0].supply.clone();

        let Transition::Paused(pending) = play_c146_with_decisions(&mut game) else {
            panic!("C146 must pause for the pair placement");
        };
        assert_eq!(pending.player, 0, "the owner chooses the pairs");
        let PendingKind::PlaceResourcePairsOnCard {
            source_card,
            candidate_pairs,
            count,
        } = &pending.kind
        else {
            panic!("expected the C146 placement decision, got {:?}", pending.kind);
        };
        assert_eq!(source_card, CARD);
        assert_eq!(*count, 2, "one pair per improvement in front");
        assert_eq!(candidate_pairs.as_slice(), &C146_RESOURCE_PAIRS[..]);

        // A duplicated pair is rejected atomically: nothing is stored
        // and the decision stays open. (The rejected resolution is
        // attempted on a clone so the live decision remains usable even
        // if a future resume path commits before validating.)
        let mut probe = game.clone();
        assert!(
            probe
                .resolve_pending_and_resume(PendingResolution::PlaceResourcePairsOnCard {
                    pairs: vec![(Good::Wood, Good::Clay), (Good::Wood, Good::Clay)],
                })
                .is_err(),
            "the same pair twice must be rejected"
        );

        let chosen = vec![(Good::Wood, Good::Clay), (Good::Clay, Good::Stone)];
        let outcome = game
            .resolve_pending_and_resume(PendingResolution::PlaceResourcePairsOnCard {
                pairs: chosen.clone(),
            })
            .expect("placement resolves");
        assert_eq!(outcome, Transition::Completed);
        assert_eq!(stored_pairs(&game), chosen);
        // The pairs come from the general supply: seat 0's supply is
        // untouched by the placement.
        assert_eq!(game.public.players[0].supply, supply_before);
        assert!(
            game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == CARD),
            "C146 stays in the played area"
        );
        assert!(game.pending().is_none());
        game.validate().expect("state stays valid");
    }

    /// With more improvements in front than there are distinct pairs,
    /// the placement is capped at the six possible pairs, and the
    /// headless one-shot path takes the canonical first six (all of
    /// them) without pausing.
    #[test]
    fn c146_on_play_placement_is_capped_at_the_six_distinct_pairs() {
        let mut game = c146_game(3);
        for imp in Improvement::ALL.iter().take(7) {
            give_improvement(&mut game, *imp);
        }
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.to_owned(),
            },
        })
        .expect("headless C146 play resolves its placement by default");
        let pairs = stored_pairs(&game);
        assert_eq!(pairs.len(), 6, "at most the six distinct pairs exist");
        assert_eq!(pairs.as_slice(), &C146_RESOURCE_PAIRS[..]);
        for (a, b) in &pairs {
            assert_ne!(a, b, "pair goods are different building resources");
            assert!(
                matches!(a, Good::Wood | Good::Clay | Good::Reed | Good::Stone)
                    && matches!(b, Good::Wood | Good::Clay | Good::Reed | Good::Stone),
                "pairs contain building resources only"
            );
        }
        assert!(game.pending().is_none());
        game.validate().expect("state stays valid");
    }

    /// A 3-player game where seat 0 already holds C146 in play with
    /// `pairs` stored on it, and the House Redevelopment round card is
    /// revealed first so any seat can renovate.
    pub(crate) fn c146_claim_game(pairs: Vec<(Good, Good)>) -> Game {
        let mut game = c146_game(3);
        game.cards.hands[0].retain(|id| id != CARD);
        game.cards.undealt.retain(|id| id != CARD);
        game.public.players[0].played_cards.push(CARD.to_owned());
        {
            let storage = game.public.card_storage_mut(0, CARD);
            for (a, b) in pairs {
                storage.push_pair(a, b);
            }
        }
        if game.public.revealed[0] != RoundCard::HouseRedevelopment {
            let index = game
                .hidden_round_deck
                .iter()
                .position(|&card| card == RoundCard::HouseRedevelopment)
                .expect("House Redevelopment is in the round deck");
            let original = game.public.revealed[0];
            game.public.revealed[0] = RoundCard::HouseRedevelopment;
            game.hidden_round_deck[index] = original;
        }
        game
    }

    fn renovate(game: &mut Game, seat: usize) -> Transition {
        game.public.active_player = seat;
        game.apply_with_decisions(Action {
            space: Space::HouseRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        })
        .expect("renovation legal")
    }

    pub(crate) fn stock_renovation_supplies(game: &mut Game, seat: usize) {
        let supply = &mut game.public.players[seat].supply;
        supply.clay = 2;
        supply.reed = 1;
        supply.wood = 3;
    }

    /// Contract `C146-claim-pair`: when another player renovates, the
    /// owner may move one placed pair into their own supply; declining
    /// and the owner's own renovation change nothing.
    #[test]
    fn c146_other_player_renovation_offers_one_pair_claim() {
        for claim in [true, false] {
            let mut game = c146_claim_game(vec![
                (Good::Wood, Good::Clay),
                (Good::Stone, Good::Reed),
            ]);
            stock_renovation_supplies(&mut game, 1);
            let before = game.public.players[0].clone();

            let Transition::Paused(pending) = renovate(&mut game, 1) else {
                panic!("another player's renovation must offer the C146 claim");
            };
            assert_eq!(pending.player, 0, "the claim is the owner's decision");
            let PendingKind::ClaimPlacedResourcePair {
                source_card,
                available_pairs,
            } = &pending.kind
            else {
                panic!("expected the C146 claim decision, got {:?}", pending.kind);
            };
            assert_eq!(source_card, CARD);
            assert_eq!(
                available_pairs,
                &vec![(Good::Wood, Good::Clay), (Good::Stone, Good::Reed)]
            );

            let outcome = game
                .resolve_pending_and_resume(PendingResolution::ClaimPlacedResourcePair {
                    pair: claim.then_some((Good::Wood, Good::Clay)),
                })
                .expect("claim resolves");
            assert_eq!(outcome, Transition::Completed);
            let owner = &game.public.players[0];
            assert_eq!(owner.supply.wood, before.supply.wood + u32::from(claim));
            assert_eq!(owner.supply.clay, before.supply.clay + u32::from(claim));
            assert_eq!(owner.supply.stone, before.supply.stone);
            assert_eq!(owner.supply.reed, before.supply.reed);
            assert_eq!(
                stored_pairs(&game).len(),
                if claim { 1 } else { 2 },
                "claiming removes exactly one pair"
            );
            if claim {
                assert_eq!(stored_pairs(&game), vec![(Good::Stone, Good::Reed)]);
            }
            assert_eq!(game.public.players[1].house, House::Clay);
            assert!(game.pending().is_none());
            game.validate().expect("state stays valid");
        }
    }

    #[test]
    fn c146_claim_is_not_offered_without_pairs_on_own_renovation_or_room_build() {
        // No pair standing on the card: another player's renovation
        // offers nothing.
        {
            let mut game = c146_claim_game(vec![]);
            stock_renovation_supplies(&mut game, 1);
            let before = game.public.players[0].clone();
            assert_eq!(renovate(&mut game, 1), Transition::Completed);
            assert!(game.pending().is_none());
            assert_supply_eq(&game.public.players[0].supply, &before.supply);
            game.validate().expect("state stays valid");
        }
        // The owner renovating their own house never offers the claim.
        {
            let mut game = c146_claim_game(vec![(Good::Wood, Good::Clay)]);
            stock_renovation_supplies(&mut game, 0);
            assert_eq!(renovate(&mut game, 0), Transition::Completed);
            assert!(game.pending().is_none());
            assert_eq!(stored_pairs(&game), vec![(Good::Wood, Good::Clay)]);
            assert_eq!(game.public.players[0].house, House::Clay);
            game.validate().expect("state stays valid");
        }
        // Building a room is not a renovation: no offer.
        {
            let mut game = c146_claim_game(vec![(Good::Wood, Good::Clay)]);
            let supply = &mut game.public.players[1].supply;
            supply.clay = 1;
            supply.reed = 2;
            supply.wood = 5;
            let before = game.public.players[0].clone();
            game.public.active_player = 1;
            let transition = game
                .apply_with_decisions(Action {
                    space: Space::FarmExpansion,
                    detail: Detail::Build {
                        rooms: vec![1],
                        stables: vec![],
                    },
                })
                .expect("room build legal");
            assert_eq!(transition, Transition::Completed);
            assert!(game.pending().is_none());
            assert_supply_eq(&game.public.players[0].supply, &before.supply);
            assert_eq!(stored_pairs(&game), vec![(Good::Wood, Good::Clay)]);
            game.validate().expect("state stays valid");
        }
    }

    /// Regression (independent review P1): when the renovating player's
    /// After clay-construction scan pauses for a trigger-order choice,
    /// the resumed scan re-offers the C146 claim through
    /// `commit_second_pause`. That stamp must preserve the card owner
    /// (another seat) as the decider — not the renovating actor — or
    /// the claim can never move a pair out of the owner's storage.
    #[test]
    fn c146_claim_after_scan_pause_keeps_owner_as_decider() {
        // A 4-player game (B168 is 4-player only) with C146 in play at
        // seat 0 holding two pairs, mirroring `c146_claim_game`.
        let mut game = c146_game(4);
        assert!(
            game.card_set.definition("B168").is_some(),
            "B168 fixture card must be in the 4-player set"
        );
        game.cards.hands[0].retain(|id| id != CARD);
        game.cards.undealt.retain(|id| id != CARD);
        game.public.players[0].played_cards.push(CARD.to_owned());
        {
            let storage = game.public.card_storage_mut(0, CARD);
            storage.push_pair(Good::Wood, Good::Clay);
            storage.push_pair(Good::Stone, Good::Reed);
        }
        if game.public.revealed[0] != RoundCard::HouseRedevelopment {
            let index = game
                .hidden_round_deck
                .iter()
                .position(|&card| card == RoundCard::HouseRedevelopment)
                .expect("House Redevelopment is in the round deck");
            let original = game.public.revealed[0];
            game.public.revealed[0] = RoundCard::HouseRedevelopment;
            game.hidden_round_deck[index] = original;
        }
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != "B168");
        }
        game.cards.undealt.retain(|id| id != "B168");
        // B168 牧畜の達人 carries two simultaneous renovation triggers
        // (food gain + per-stabled-pasture animal gain), so the actor's
        // After scan pauses with ChooseTriggerOrder before the claim
        // can be offered.
        game.public.players[1]
            .played_cards
            .push("B168".to_owned());
        stock_renovation_supplies(&mut game, 1);
        let before = game.public.players[0].clone();

        let Transition::Paused(order) = renovate(&mut game, 1) else {
            panic!("the actor's scan pause must come first");
        };
        assert!(
            matches!(&order.kind, PendingKind::ChooseTriggerOrder { .. }),
            "expected ChooseTriggerOrder, got {:?}",
            order.kind
        );
        let outcome = game
            .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
                chosen_order: vec![0, 1],
            })
            .expect("trigger order resolves");
        let Transition::Paused(pending) = outcome else {
            panic!("the resumed scan must offer the C146 claim, got {outcome:?}");
        };
        assert_eq!(
            pending.player, 0,
            "the claim decider must stay the card owner, not the actor"
        );
        assert!(
            matches!(
                &pending.kind,
                PendingKind::ClaimPlacedResourcePair { .. }
            ),
            "expected the claim decision, got {:?}",
            pending.kind
        );

        let outcome = game
            .resolve_pending_and_resume(PendingResolution::ClaimPlacedResourcePair {
                pair: Some((Good::Wood, Good::Clay)),
            })
            .expect("claim resolves");
        assert_eq!(outcome, Transition::Completed);
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.wood, before.supply.wood + 1);
        assert_eq!(owner.supply.clay, before.supply.clay + 1);
        assert_eq!(stored_pairs(&game), vec![(Good::Stone, Good::Reed)]);
        assert!(game.pending().is_none());
    }

    /// Regression (independent review P1): when B109 紙すき is already
    /// in play, its optional-pay offer stamps the single pending slot
    /// during `dispatch_play` before the C146 placement scan can run.
    /// Resolving that offer must re-derive the placement decision on
    /// resume instead of losing the printed placement entirely.
    #[test]
    fn c146_placement_survives_b109_offer_preempting_dispatch_play() {
        let mut game = c146_game(3);
        give_improvement(&mut game, Improvement::Fireplace2);
        give_improvement(&mut game, Improvement::Fireplace3);
        assert!(
            game.card_set.definition("B109").is_some(),
            "B109 fixture card must be in the set"
        );
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != "B109");
        }
        game.cards.undealt.retain(|id| id != "B109");
        game.public.players[0]
            .played_cards
            .push("B109".to_owned());
        game.public.players[0].supply.wood = 2;
        game.public.players[0].supply.food = 3;

        let Transition::Paused(first) = play_c146_with_decisions(&mut game) else {
            panic!("the B109 offer must pause first");
        };
        assert!(
            matches!(&first.kind, PendingKind::Custom { source_card, .. } if source_card == "B109"),
            "first pause must be the B109 offer, got {:?}",
            first.kind
        );
        let outcome = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({ "confirmed": false }),
            })
            .expect("declining B109 resolves");
        let Transition::Paused(pending) = outcome else {
            panic!("C146 placement must be re-offered after the B109 offer, got {outcome:?}");
        };
        assert_eq!(pending.player, 0);
        let PendingKind::PlaceResourcePairsOnCard {
            source_card, count, ..
        } = &pending.kind
        else {
            panic!("expected the C146 placement decision, got {:?}", pending.kind);
        };
        assert_eq!(source_card, CARD);
        assert_eq!(*count, 2, "one pair per improvement in front");

        let chosen = vec![(Good::Wood, Good::Clay), (Good::Clay, Good::Stone)];
        let outcome = game
            .resolve_pending_and_resume(PendingResolution::PlaceResourcePairsOnCard {
                pairs: chosen.clone(),
            })
            .expect("placement resolves");
        assert_eq!(outcome, Transition::Completed);
        assert_eq!(stored_pairs(&game), chosen);
        assert_eq!(
            game.public.players[0].supply.wood, 2,
            "declining B109 pays no wood and placement comes from general supply"
        );
        assert!(game.pending().is_none());
    }
}
