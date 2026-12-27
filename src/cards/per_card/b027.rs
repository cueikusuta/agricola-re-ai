// B027 工具箱 (Toolbox) - per-card definition (Issue #2875, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source for this card):
//   「労働フェイズに部屋か、厩か、柵を1つ以上建設するたびにその手番の後で、
//     大きい進歩の「家具製作所」「製陶所」「カゴ製作所」のうち1つを建設できる。」
// In the work phase, after a turn in which at least 1 room, stable or fence
// was built, you may build one of the major improvements Joinery / Pottery /
// Basketmaker's Workshop (paying its normal cost).
//
// Cost: 1 wood (ledger `wood:1`, spec play.cost), no prerequisite, 0 printed
// points, stays in the played area.
//
// Mechanism (the B026 耕地の垣根 card-specific shape): the card-specific
// `CardEffect::AfterTurnBuildWorkshopGrant` rides the after-worker dispatch
// (`EventKind::WorkerPlaced` with the engine's pre-action player snapshot —
// the same snapshot-diff trigger family as A074 厩の木 /
// AfterStableBuildPlaceGoodOnRoundSpaces). The offer opens once for the
// owner's OWN work turn whose snapshot diff shows at least one new room
// (`Player::rooms`), stable (`Player::stables_committed`) or fence edge
// (`Player::fences`) — the spec's `built_this_turn` reading of the printed
// 「1つ以上建設するたびに」 (data/bga-card-specs/B027.json: trigger
// after_own_turn, built_this_turn minimum 1, amount 1): one turn is one
// worker placement, so several builds inside one action still open a single
// offer. Renovation (house upgrade without new rooms), plowing, family
// growth and improvement purchases change none of the three counters, so
// they never open the offer. The offered options are the workshops of the
// printed closed list still standing in the improvement market (家具製作所
// Joinery / 製陶所 Pottery / カゴ製作所 Basketry — each a single physical
// copy); an empty list never opens a decision. The decision
// (`PendingKind::AfterTurnBuildWorkshop`) is optional: declining is the
// printed 「〜できる」, and an accepted build runs through the canonical
// `engine::buy_major_improvement` purchase (normal cost, Well schedule side
// effect, E144 Wares Salesman) like the A095 granted major-improvement
// action. Headless one-shot `apply` resolves without a decision (E115 /
// B016 / B026 precedent: the printed "may" declines and no resources move).
//
// Mechanism cross-check (well-known open-source Agricola engine):
// titanxxh/open-agricola models the same printed text as a per-turn flag
// (`windowOfferedTurnToken`) gated on the work phase and on
// `roomTypeBuiltThisTurn` / `hasBuiltStableThisTurn` / `hasBuiltFenceThisTurn`,
// offering one build from `WORKSHOP_IDS` — the same closed three-workshop
// list, once per turn rather than once per individual build
// (https://github.com/titanxxh/open-agricola/blob/main/shared/cards/B/B027_Toolbox.ts).
//
// Sources: ledger card_text row B027 (source_url
// https://agricola.cloudfree.jp/?p=3230, checked 2026-12-09; eligibility
// basis consul_dirigens_rule, official rules
// https://shop.asmodee.ca/img/product/description/EN-AGRICOLA-CONSUL_DIRIGENS-RULES.pdf)
// and the spec JSON data/bga-card-specs/B027.json (`bga_checked`, no
// unresolved fields; test contract B027-major-improvement).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for B027 工具箱 (Toolbox).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B027".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![CardEffect::AfterTurnBuildWorkshopGrant],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardEffect, CardKind, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Improvement, RoundCard, Space, Tile};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    #[test]
    fn b027_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, "B027");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(crate::model::Good::Wood, 1)]);
        assert_eq!(definition.points, 0);
        assert_eq!(
            definition.effects,
            vec![CardEffect::AfterTurnBuildWorkshopGrant]
        );
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
    }

    #[test]
    fn b027_is_collected_by_the_generated_per_card_registration() {
        // build.rs collects src/cards/per_card/*.rs automatically; the card
        // must reach the default pool through all_per_card_definitions()
        // (the same chain every other per-card file rides) and the full
        // game catalog.
        assert!(all_per_card_definitions()
            .iter()
            .any(|card| card.id == "B027"));
        assert!(card_set_for_game(2, true).definition("B027").is_some());
    }

    /// A 2-player full-catalog game where seat 0 has played the 1-wood B027
    /// at the Meeting Place and it is seat 0's turn again (the B026 fixture
    /// pattern). Every behavior test below plays through the production
    /// dispatcher, pause and resume path.
    fn b027_game() -> Game {
        let cards = card_set_for_game(2, true);
        assert!(cards.definition("B027").is_some());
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
            .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "B027")
            .map(|card| card.id.clone())
            .collect();
        minors.sort();
        minors.dedup();
        // `from_hands` requires every seat to hold exactly seven occupations
        // and seven minor improvements; B027 itself is one of seat 0's seven
        // minors.
        assert!(occupations.len() >= 14 && minors.len() >= 13);
        let mut seat0_hand = vec!["B027".to_string()];
        seat0_hand.extend(occupations.iter().take(7).cloned());
        seat0_hand.extend(minors.iter().take(6).cloned());
        let mut seat1_hand: Vec<String> = occupations.iter().skip(7).take(7).cloned().collect();
        seat1_hand.extend(minors.iter().skip(6).take(7).cloned());
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 2875,
                additional_action_space_enabled: false,
            },
            cards,
            vec![seat0_hand, seat1_hand],
            0,
        )
        .unwrap();
        assert_eq!(game.public.active_player, 0, "seat 0 must start");
        // B027 costs 1 wood; make sure the Meeting Place play can pay it
        // regardless of the deal's starting supplies.
        game.public.players[0].supply.wood += 1;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "B027".to_string(),
            },
        })
        .expect("B027 must be playable at the Meeting Place");
        assert!(
            game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "B027"),
            "B027 entered the played area"
        );
        assert!(!game.has_pending(), "playing B027 raises no decision");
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
    /// the deck (the tests/d056_slaughterhouse.rs setup idiom) so the fencing
    /// scenario can place a worker on the Fencing space in round 1.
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

    /// The three printed workshops in offer order, as the decision must list
    /// them while all of them still stand in the market.
    fn expected_options() -> Vec<Improvement> {
        vec![
            Improvement::Joinery,
            Improvement::Pottery,
            Improvement::Basketry,
        ]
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

    fn market_contains(game: &Game, item: Improvement) -> bool {
        game.public.improvement_market.contains(&item)
    }

    /// Contract `B027-major-improvement` (data/bga-card-tests/B027.json):
    /// a work-phase turn that builds a room opens the accept/decline offer;
    /// accepting builds the chosen workshop from the market at its normal
    /// cost.
    #[test]
    fn b027_room_build_opens_the_workshop_offer() {
        let mut game = b027_game();
        let owner = &mut game.public.players[0];
        owner.supply.wood = 8;
        owner.supply.reed = 2;
        owner.supply.stone = 2;
        let market_before = game.public.improvement_market.clone();

        let transition = game
            .apply_with_decisions(Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![1],
                    stables: vec![],
                },
            })
            .unwrap();
        let pending = match transition {
            Transition::Paused(decision) => decision,
            Transition::Completed => panic!("B027 must pause with the workshop offer"),
        };
        assert_eq!(pending.player, 0, "the offer goes to the B027 owner");
        assert_eq!(
            pending.kind,
            PendingKind::AfterTurnBuildWorkshop {
                source_card: "B027".to_string(),
                options: expected_options(),
            }
        );
        assert!(
            matches!(game.public.players[0].farm[1].tile, Tile::Room),
            "the room was built before the offer"
        );
        assert!(
            market_contains(&game, Improvement::Joinery),
            "no workshop leaves the market while the offer is open"
        );

        let done = game
            .resolve_pending_and_resume(PendingResolution::AfterTurnBuildWorkshop {
                option: Some(0),
            })
            .unwrap();
        assert_eq!(done, Transition::Completed);

        let owner = &game.public.players[0];
        assert!(
            owner.improvements.contains(&Improvement::Joinery),
            "the accepted build moved Joinery to the owner"
        );
        assert!(
            !market_contains(&game, Improvement::Joinery),
            "Joinery left the market"
        );
        assert_eq!(
            owner.supply.wood,
            8 - 5 - 2,
            "the room paid 5 wood and Joinery its normal 2 wood"
        );
        assert_eq!(owner.supply.reed, 0, "the room paid its 2 reed");
        assert_eq!(owner.supply.stone, 0, "Joinery paid its 2 stone");
        assert!(!game.has_pending(), "the action completed after resolution");
        let _ = market_before;
    }

    /// The printed 「〜できる」 can be declined: no workshop is built and no
    /// resources move.
    #[test]
    fn b027_declined_changes_nothing() {
        let mut game = b027_game();
        let owner = &mut game.public.players[0];
        owner.supply.wood = 8;
        owner.supply.reed = 2;
        owner.supply.stone = 2;

        let transition = game
            .apply_with_decisions(Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![1],
                    stables: vec![],
                },
            })
            .unwrap();
        assert!(matches!(transition, Transition::Paused(_)));
        let done = game
            .resolve_pending_and_resume(PendingResolution::AfterTurnBuildWorkshop { option: None })
            .unwrap();
        assert_eq!(done, Transition::Completed);
        let owner = &game.public.players[0];
        assert!(
            !owner
                .improvements
                .iter()
                .any(|item| matches!(item, Improvement::Joinery)),
            "no workshop was built"
        );
        assert_eq!(owner.supply.wood, 3, "only the room's wood was paid");
        assert_eq!(owner.supply.stone, 2, "no stone was paid");
        assert!(market_contains(&game, Improvement::Joinery));
    }

    /// A work turn without a room, stable or fence build never opens the
    /// offer.
    #[test]
    fn b027_turn_without_build_offers_nothing() {
        let mut game = b027_game();
        // Day Laborer is already taken by seat 1 in the fixture, so the
        // inert no-build action is Fishing (a free fixed round-1 space).
        let done = game
            .apply_with_decisions(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .unwrap();
        assert_eq!(done, Transition::Completed, "no decision may open");
        assert!(!game.has_pending());
        assert!(market_contains(&game, Improvement::Joinery));
    }

    /// A stable-only 増築 use also qualifies (the printed 厩 alternative).
    #[test]
    fn b027_stable_build_opens_the_offer() {
        let mut game = b027_game();
        let owner = &mut game.public.players[0];
        owner.supply.wood = 4;
        owner.supply.clay = 2;
        owner.supply.stone = 2;

        let transition = game
            .apply_with_decisions(Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![],
                    stables: vec![1],
                },
            })
            .unwrap();
        let pending = match transition {
            Transition::Paused(decision) => decision,
            Transition::Completed => panic!("B027 must pause with the workshop offer"),
        };
        assert_eq!(
            pending.kind,
            PendingKind::AfterTurnBuildWorkshop {
                source_card: "B027".to_string(),
                options: expected_options(),
            }
        );
        assert!(
            game.public.players[0].farm[1].stable,
            "the stable was built"
        );
        // Accept the second offered workshop to pin the position mapping.
        let done = game
            .resolve_pending_and_resume(PendingResolution::AfterTurnBuildWorkshop {
                option: Some(1),
            })
            .unwrap();
        assert_eq!(done, Transition::Completed);
        let owner = &game.public.players[0];
        assert!(owner.improvements.contains(&Improvement::Pottery));
        assert_eq!(owner.supply.clay, 0, "Pottery paid its 2 clay");
        assert_eq!(owner.supply.stone, 0, "Pottery paid its 2 stone");
        assert_eq!(owner.supply.wood, 2, "only the stable's 2 wood was paid");
    }

    /// A fence build on the Fencing space also qualifies (the printed 柵
    /// alternative).
    #[test]
    fn b027_fence_build_opens_the_offer() {
        let mut game = b027_game();
        reveal(&mut game, RoundCard::Fencing);
        let owner = &mut game.public.players[0];
        owner.supply.wood = 6;

        let transition = game
            .apply_with_decisions(Action {
                space: Space::Fencing,
                detail: Detail::Fence {
                    pastures: vec![vec![4]],
                },
            })
            .unwrap();
        let pending = match transition {
            Transition::Paused(decision) => decision,
            Transition::Completed => panic!("B027 must pause with the workshop offer"),
        };
        assert_eq!(
            pending.kind,
            PendingKind::AfterTurnBuildWorkshop {
                source_card: "B027".to_string(),
                options: expected_options(),
            }
        );
        assert!(
            matches!(game.public.players[0].farm[4].tile, Tile::Pasture { .. }),
            "the pasture was fenced before the offer"
        );
        let done = game
            .resolve_pending_and_resume(PendingResolution::AfterTurnBuildWorkshop { option: None })
            .unwrap();
        assert_eq!(done, Transition::Completed);
        assert_eq!(
            game.public.players[0].supply.wood,
            6 - 4,
            "only the fence wood was paid"
        );
    }

    /// When every printed workshop already left the market (single physical
    /// copies), the qualifying build opens no decision.
    #[test]
    fn b027_no_workshop_left_in_market_offers_nothing() {
        let mut game = b027_game();
        for item in [
            Improvement::Joinery,
            Improvement::Pottery,
            Improvement::Basketry,
        ] {
            give_improvement(&mut game, 0, item);
        }
        let owner = &mut game.public.players[0];
        owner.supply.wood = 8;
        owner.supply.reed = 2;

        let done = game
            .apply_with_decisions(Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![1],
                    stables: vec![],
                },
            })
            .unwrap();
        assert_eq!(done, Transition::Completed, "no decision may open");
        assert!(!game.has_pending());
        assert!(matches!(game.public.players[0].farm[1].tile, Tile::Room));
    }

    /// Headless one-shot `apply` never pauses on the offer and never spends
    /// on a workshop (E115/B016/B026 precedent for the printed "may").
    #[test]
    fn b027_headless_apply_never_pauses_or_builds() {
        let mut game = b027_game();
        let owner = &mut game.public.players[0];
        owner.supply.wood = 8;
        owner.supply.reed = 2;
        owner.supply.stone = 2;
        let market_before = game.public.improvement_market.clone();

        game.apply(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![1],
                stables: vec![],
            },
        })
        .expect("one-shot apply resolves the optional offer as a decline");
        assert!(!game.has_pending(), "no decision may stay open");
        assert!(matches!(game.public.players[0].farm[1].tile, Tile::Room));
        assert_eq!(
            game.public.players[0].supply.wood, 3,
            "only the room's wood was paid"
        );
        assert_eq!(game.public.improvement_market, market_before);
    }
}
