// D027 再教育 (Retraining) - per-card definition (Issue #3046, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source for this card):
//   「改築した手番の終わりに、あなたの家具製作所を製陶所に、もしくは製陶所を
//     カゴ製作所に交換できる。」)
// At the end of the turn in which you renovate, you may exchange your
// Joinery (家具製作所) for the Pottery (製陶所), or your Pottery for the
// Basketmaker's Workshop (カゴ製作所).
//
// Cost: 1 food (ledger `food:1`, spec play.cost), prerequisite 1 played
// occupation, 1 printed point, stays in the played area.
//
// Mechanism (the B027 工具箱 card-specific shape): the card-specific
// `CardEffect::AfterTurnRetrainingSwapOffer` rides the after-worker dispatch
// (`EventKind::WorkerPlaced` with the engine's pre-action player snapshot —
// the same snapshot-diff trigger family as A074 厩の木 / B027). The offer
// opens once for the owner's OWN work turn whose snapshot diff shows a house
// material change (`Player::house != prev.house`): one turn is one worker
// placement, so one renovation turn opens a single offer
// (`docs/rule-decisions.md`: 「D027は改築手番終了時に任意1回交換」). The
// offered options are the printed swaps whose source improvement the owner
// holds and whose target still stands in the improvement market (家具製作所
// Joinery → 製陶所 Pottery, 製陶所 Pottery → カゴ製作所 Basketry — each a
// single physical copy); an empty list never opens a decision. The decision
// (`PendingKind::AfterTurnRetrainingSwapOffer`) is optional: declining is the
// printed 「〜できる」, and an accepted swap runs the pure exchange through
// the shared `anytime_free_action_ops::apply_retraining_major_swap` helper —
// the owned source returns to the market and the target leaves it, with no
// cost and no build/purchase hooks (`docs/rule-decisions.md` 2026-12-22 D080
// record: the D027 swap is 「建設」ではなく交換, so D080/E128-style build
// triggers never fire). Headless one-shot `apply` resolves without a decision
// (E115/B016/B026/B027 precedent: the printed "may" declines and nothing
// moves).
//
// Known boundary (recorded, not guessed): a renovation performed through an
// anytime free action BEFORE the turn's worker placement (D013 こて / E013
// 改修資材 owners) is already part of the pre-action snapshot, so it does not
// open the offer on that turn's after-worker dispatch; the printed main
// channel — the House Redevelopment action and card-granted renovations
// inside the placement — is fully covered.
//
// Sources: ledger card_text row D027 (source_url
// https://agricola.cloudfree.jp/?p=2894, checked 2026-11-09; eligibility
// basis consul_dirigens_rule, official rules
// https://shop.asmodee.ca/img/product/description/EN-AGRICOLA-CONSUL_DIRIGENS-RULES.pdf)
// and the spec JSON data/bga-card-specs/D027.json (interpretation note:
// 「改築した手番の終わりに任意で1回…交換できる」) with test contract
// data/bga-card-tests/D027.json (D027-furniture-to-pottery,
// D027-pottery-to-basket).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for D027 再教育 (Retraining).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D027".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 1)],
        points: 1,
        effects: vec![
            CardEffect::Prerequisite {
                rule: crate::cards::CardRequirement::MinimumOccupations(1),
            },
            CardEffect::AfterTurnRetrainingSwapOffer,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::anytime_free_action_ops::RetrainingSwap;
    use crate::cards::{
        all_per_card_definitions, can_play, card_definition as registry_card_definition,
        card_set_for_game, CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, House, Improvement, Player, RoundCard, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    const CARD: &str = "D027";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D027.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D027.json"
    ));

    #[test]
    fn d027_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "D027");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Food, 1)]);
        assert_eq!(definition.points, 1);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(definition.effects.len(), 2);
        assert!(definition.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::Prerequisite {
                rule: crate::cards::CardRequirement::MinimumOccupations(1)
            }
        )));
        assert!(
            definition
                .effects
                .iter()
                .any(|effect| matches!(effect, CardEffect::AfterTurnRetrainingSwapOffer)),
            "the live end-of-renovation-turn swap offer rides the definition"
        );

        // Prerequisite gate: one played occupation plus the 1-food cost.
        let occupation = CardDefinition {
            use_limit: None,
            id: "OCC1".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        };
        let set = CardSet {
            definitions: vec![occupation, card_definition()],
        };
        let def = set.definition(CARD).expect("D027 in the probe set");
        let mut player = Player::new(0, 0);
        assert!(!can_play(&set, def, &player, 1, 0), "no occupation yet");
        player.played_cards.push("OCC1".to_owned());
        assert!(!can_play(&set, def, &player, 1, 0), "no food for the cost");
        player.supply.food = 1;
        assert!(can_play(&set, def, &player, 1, 0));

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D027 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "再教育");
        assert_eq!(spec["identity"]["name_en"], "Retraining");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "food", "amount": 1 }])
        );
        assert_eq!(
            spec["play"]["prerequisites"],
            serde_json::json!([{ "predicate": "occupation_count", "params": { "n": 1 } }])
        );
        assert_eq!(spec["play"]["printed_points"], 1);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("D027 contract");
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
        assert_eq!(
            cases,
            vec!["D027-furniture-to-pottery", "D027-pottery-to-basket"]
        );
        assert_eq!(cases, spec_ids);
    }

    #[test]
    fn d027_is_collected_by_the_generated_per_card_registration() {
        // build.rs collects src/cards/per_card/*.rs automatically; the card
        // must reach the default registry and the deal pools through
        // all_per_card_definitions() (the same chain every other per-card
        // file rides) while staying out of the A/B two-player preset.
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "exactly one definition site (the band-D stub moved here)"
        );
        assert!(crate::registry::build_default_registry()
            .expect("default registry builds")
            .get_by_external(CARD)
            .is_some());
        assert!(registry_card_definition(CARD).is_some());
        // D027 joins the standard deal pools now that the post-renovation-turn
        // swap is wired (tests/unified_deal_pool.rs
        // `d027_is_catalogued_with_its_prerequisite_and_dealt_once_the_exchange_is_wired`).
        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .unwrap_or_else(|| panic!("D027 must join the {players}-player pool"));
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Food, 1)]);
            assert_eq!(card.points, 1);
        }
        let preset = crate::cards::verified_basic_card_set(2).expect("two-player preset");
        assert!(preset.definition(CARD).is_none());
    }

    /// A 2-player full-catalog game where seat 0 has played the 1-food D027
    /// at the Meeting Place (after seeding the printed 1-occupation
    /// prerequisite) and it is seat 0's turn again (the B027 fixture
    /// pattern). Every behaviour test below plays through the production
    /// dispatcher, pause and resume path.
    fn d027_game() -> Game {
        // D027 is dealt into the standard 2p deal set (the pool admission is
        // the surviving intent of the superseded PR), so the fixture uses the
        // dealt set directly.
        let cards = card_set_for_game(2, true);
        assert!(cards.definition(CARD).is_some());
        let mut occupations: Vec<String> = cards
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation)
            .map(|card| card.id.clone())
            .collect();
        occupations.sort();
        occupations.dedup();
        let mut minors: Vec<String> = cards
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement && card.id != CARD)
            .map(|card| card.id.clone())
            .collect();
        minors.sort();
        minors.dedup();
        // `from_hands` requires every seat to hold exactly seven occupations
        // and seven minor improvements; D027 itself is one of seat 0's seven
        // minors.
        assert!(occupations.len() >= 14 && minors.len() >= 13);
        let mut seat0_hand = vec![CARD.to_string()];
        seat0_hand.extend(occupations.iter().take(7).cloned());
        seat0_hand.extend(minors.iter().take(6).cloned());
        let mut seat1_hand: Vec<String> = occupations.iter().skip(7).take(7).cloned().collect();
        seat1_hand.extend(minors.iter().skip(6).take(7).cloned());
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3046,
                additional_action_space_enabled: false,
            },
            cards,
            vec![seat0_hand, seat1_hand],
            0,
        )
        .unwrap();
        assert_eq!(game.public.active_player, 0, "seat 0 must start");
        // The printed prerequisite (1 played occupation): move one of seat
        // 0's dealt occupations to the played area before the D027 play.
        let position = game.cards.hands[0]
            .iter()
            .position(|id| {
                registry_card_definition(id).is_some_and(|card| card.kind == CardKind::Occupation)
            })
            .expect("seat 0 holds a dealt occupation");
        let occupation = game.cards.hands[0].remove(position);
        game.public.players[0].played_cards.push(occupation);
        // D027 costs 1 food; make sure the Meeting Place play can pay it
        // regardless of the deal's starting supplies.
        game.public.players[0].supply.food += 1;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_string(),
            },
        })
        .expect("D027 must be playable at the Meeting Place");
        assert!(
            game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == CARD),
            "D027 entered the played area"
        );
        assert!(!game.has_pending(), "playing D027 raises no decision");
        assert_eq!(game.public.active_player, 1, "seat 1 moves next");
        // Seat 1 takes an inert action so seat 0 becomes the actor again.
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.active_player, 0, "seat 0 acts again");
        game
    }

    /// Reveal a round card in the current round without touching the rest of
    /// the deck (the B027 fixture idiom) so the renovation scenario can place
    /// a worker on the House Redevelopment space in round 1.
    fn reveal(game: &mut Game, target: RoundCard) {
        if game.public.revealed.contains(&target) {
            return;
        }
        let index = game
            .hidden_round_deck
            .iter()
            .position(|&card| card == target)
            .expect("card is still hidden");
        let swap = game.public.revealed.len() - 1;
        let displaced = game.public.revealed[swap];
        game.public.revealed[swap] = target;
        game.hidden_round_deck[index] = displaced;
    }

    /// Moves a major improvement from the market to seat 0, keeping the
    /// "exactly one physical copy" invariant of `Game::validate` (the B029
    /// fixture idiom).
    fn give_improvement(game: &mut Game, player: usize, item: Improvement) {
        let index = game
            .public
            .improvement_market
            .iter()
            .position(|&entry| entry == item)
            .expect("improvement starts in the market");
        game.public.improvement_market.remove(index);
        game.public.players[player].improvements.push(item);
    }

    /// Renovates seat 0's two-room wooden house to clay through the
    /// House Redevelopment space (1 reed + 1 clay per room) and returns the
    /// resulting transition.
    fn renovate_seat0(game: &mut Game) -> Transition {
        reveal(game, RoundCard::HouseRedevelopment);
        let owner = &mut game.public.players[0];
        owner.supply.reed = 1;
        owner.supply.clay = 2;
        game.apply_with_decisions(Action {
            space: Space::HouseRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        })
        .unwrap()
    }

    /// Contract `D027-furniture-to-pottery` (data/bga-card-tests/D027.json):
    /// a renovation turn opens the accept/decline offer and accepting
    /// exchanges the owned Joinery for the market's Pottery — the source
    /// returns to the market, no cost is paid.
    #[test]
    fn d027_renovation_turn_opens_the_joinery_to_pottery_swap_offer() {
        let mut game = d027_game();
        give_improvement(&mut game, 0, Improvement::Joinery);
        assert!(game
            .public
            .improvement_market
            .contains(&Improvement::Pottery));

        let transition = renovate_seat0(&mut game);
        let pending = match transition {
            Transition::Paused(decision) => decision,
            Transition::Completed => panic!("D027 must pause with the swap offer"),
        };
        assert_eq!(pending.player, 0, "the offer goes to the D027 owner");
        assert_eq!(
            pending.kind,
            PendingKind::AfterTurnRetrainingSwapOffer {
                source_card: CARD.to_string(),
                options: vec![RetrainingSwap::JoineryToPottery],
            }
        );
        assert_eq!(
            game.public.players[0].house,
            House::Clay,
            "the renovation completed before the offer"
        );
        assert!(
            game.public
                .improvement_market
                .contains(&Improvement::Pottery),
            "no improvement leaves the market while the offer is open"
        );

        let done = game
            .resolve_pending_and_resume(PendingResolution::AfterTurnRetrainingSwapOffer {
                option: Some(0),
            })
            .unwrap();
        assert_eq!(done, Transition::Completed);

        let owner = &game.public.players[0];
        assert!(
            owner.improvements.contains(&Improvement::Pottery),
            "the accepted swap moved Pottery to the owner"
        );
        assert!(
            !owner.improvements.contains(&Improvement::Joinery),
            "the Joinery left the owner"
        );
        assert!(game
            .public
            .improvement_market
            .contains(&Improvement::Joinery));
        assert!(!game
            .public
            .improvement_market
            .contains(&Improvement::Pottery));
        assert!(!game.has_pending(), "the action completed after resolution");
        game.validate()
            .expect("valid game state after the D027 swap");
    }

    /// Contract `D027-pottery-to-basket` (data/bga-card-tests/D027.json): an
    /// owner holding the Pottery may instead exchange it for the market's
    /// Basketmaker's Workshop.
    #[test]
    fn d027_renovation_turn_opens_the_pottery_to_basketry_swap_offer() {
        let mut game = d027_game();
        give_improvement(&mut game, 0, Improvement::Pottery);
        assert!(game
            .public
            .improvement_market
            .contains(&Improvement::Basketry));

        let transition = renovate_seat0(&mut game);
        let pending = match transition {
            Transition::Paused(decision) => decision,
            Transition::Completed => panic!("D027 must pause with the swap offer"),
        };
        assert_eq!(
            pending.kind,
            PendingKind::AfterTurnRetrainingSwapOffer {
                source_card: CARD.to_string(),
                options: vec![RetrainingSwap::PotteryToBasketry],
            }
        );

        game.resolve_pending_and_resume(PendingResolution::AfterTurnRetrainingSwapOffer {
            option: Some(0),
        })
        .unwrap();
        let owner = &game.public.players[0];
        assert!(owner.improvements.contains(&Improvement::Basketry));
        assert!(!owner.improvements.contains(&Improvement::Pottery));
        assert!(game
            .public
            .improvement_market
            .contains(&Improvement::Pottery));
        assert!(!game
            .public
            .improvement_market
            .contains(&Improvement::Basketry));
        game.validate()
            .expect("valid game state after the second-tier swap");
    }

    /// The printed 「〜できる」 can be declined: no improvement moves.
    #[test]
    fn d027_declined_swap_changes_nothing() {
        let mut game = d027_game();
        give_improvement(&mut game, 0, Improvement::Joinery);
        let market_before = game.public.improvement_market.clone();

        let transition = renovate_seat0(&mut game);
        assert!(matches!(transition, Transition::Paused(_)));
        let done = game
            .resolve_pending_and_resume(PendingResolution::AfterTurnRetrainingSwapOffer {
                option: None,
            })
            .unwrap();
        assert_eq!(done, Transition::Completed);
        let owner = &game.public.players[0];
        assert!(owner.improvements.contains(&Improvement::Joinery));
        assert_eq!(game.public.improvement_market, market_before);
        assert_eq!(owner.house, House::Clay, "only the renovation happened");
    }

    /// A work turn without a renovation never opens the offer.
    #[test]
    fn d027_turn_without_renovation_offers_nothing() {
        let mut game = d027_game();
        give_improvement(&mut game, 0, Improvement::Joinery);

        // Day Laborer is already taken by seat 1 in the fixture, so the inert
        // no-renovation action is Fishing (a free fixed round-1 space).
        let done = game
            .apply_with_decisions(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .unwrap();
        assert_eq!(done, Transition::Completed, "no decision may open");
        assert!(!game.has_pending());
        assert_eq!(game.public.players[0].house, House::Wood);
        assert!(game
            .public
            .improvement_market
            .contains(&Improvement::Pottery));
    }

    /// The offer only lists swaps the owner can actually make: an owner
    /// holding neither Joinery nor Pottery gets no decision on a renovation
    /// turn, and a Joinery owner whose Pottery already left the market gets
    /// none either (each workshop is a single physical copy).
    #[test]
    fn d027_without_an_eligible_swap_offers_nothing() {
        // Case 1: the owner holds no Joinery and no Pottery.
        let mut game = d027_game();
        let done = renovate_seat0(&mut game);
        assert_eq!(done, Transition::Completed, "no decision may open");
        assert!(!game.has_pending());
        assert_eq!(game.public.players[0].house, House::Clay);

        // Case 2: the owner holds the Joinery but the Pottery is gone from
        // the market (seat 1 holds it).
        let mut game = d027_game();
        give_improvement(&mut game, 0, Improvement::Joinery);
        give_improvement(&mut game, 1, Improvement::Pottery);
        let done = renovate_seat0(&mut game);
        assert_eq!(done, Transition::Completed, "no decision may open");
        assert!(!game.has_pending());
        assert!(game.public.players[0]
            .improvements
            .contains(&Improvement::Joinery));
    }

    /// Headless one-shot `apply` never pauses on the offer and never moves an
    /// improvement (E115/B016/B026/B027 precedent for the printed "may").
    #[test]
    fn d027_headless_apply_never_pauses_or_swaps() {
        let mut game = d027_game();
        give_improvement(&mut game, 0, Improvement::Joinery);
        let market_before = game.public.improvement_market.clone();

        reveal(&mut game, RoundCard::HouseRedevelopment);
        let owner = &mut game.public.players[0];
        owner.supply.reed = 1;
        owner.supply.clay = 2;
        game.apply(Action {
            space: Space::HouseRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        })
        .expect("one-shot apply resolves the optional offer as a decline");
        assert!(!game.has_pending(), "no decision may stay open");
        assert_eq!(game.public.players[0].house, House::Clay);
        assert!(game.public.players[0]
            .improvements
            .contains(&Improvement::Joinery));
        assert_eq!(game.public.improvement_market, market_before);
    }
}
