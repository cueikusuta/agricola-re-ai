// D074 Royal Wood. Record wood at payment time, before any on-play gains.
// Each player's serialized accumulator spans pending choices and repeat
// actions until next_worker_or_round closes that turn.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::{Good, Player, Space};

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        id: "D074".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 1)],
        points: 0,
        effects: vec![CardEffect::AfterTurnWoodPaidRefund {
            spaces: vec![Space::FarmExpansion],
            // The printed ratio: 1 wood back per 2 wood paid, rounded down.
            per: 2,
            refund: 1,
        }],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    }
}

pub(crate) fn expansion_wood(player: &Player, stacks: &crate::card_stack::CardStackRegistry) -> u32 {
    use crate::card_stack::{get_stack, CardStackToken};

    if !player.played_cards.iter().any(|id| id == "D074") {
        return 0;
    }
    let stored = get_stack(stacks, player.id, "E123").map_or(0, |stack| {
        stack
            .items
            .iter()
            .filter(|item| matches!(item, CardStackToken::Good(Good::Wood)))
            .count() as u32
    });
    player.supply.wood.saturating_add(stored)
}

pub(crate) fn record_payment(player: &mut Player, paid: u32) {
    if paid > 0 && player.played_cards.iter().any(|id| id == "D074") {
        let state = &mut player.special_ops;
        state.d074_wood_paid_this_turn = state.d074_wood_paid_this_turn.saturating_add(paid);
        state.d074_qualifying_this_turn = true;
    }
}

pub(crate) fn discard_payment(player: &mut Player) {
    player.special_ops.d074_wood_paid_this_turn = 0;
    player.special_ops.d074_qualifying_this_turn = false;
}

// Only the active seat has a work turn. Returning-home and harvest
// continuations may re-enter this boundary after the last turn closed.
pub(crate) fn close_turn(state: &mut crate::model::PublicState) {
    use crate::returning_home::ReturningHomeStage;

    let closed = state
        .returning_home
        .is_stage_completed(ReturningHomeStage::ReturningHomeStart);
    for (seat, player) in state.players.iter_mut().enumerate() {
        if seat == state.active_player && !closed {
            settle_d074(player);
        } else {
            discard_payment(player);
        }
    }
}

pub(crate) fn settle_d074(player: &mut Player) -> u32 {
    let paid = player.special_ops.d074_wood_paid_this_turn;
    let qualifying = player.special_ops.d074_qualifying_this_turn;
    discard_payment(player);
    if !qualifying {
        return 0;
    }
    crate::trigger_bonus_ops::apply_d074_royal_wood_turn_end(true, paid, &mut player.supply)
}

#[cfg(test)]
mod tests {
    use super::{card_definition, record_payment, settle_d074};
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardDefinition, CardKind, CardSet,
        PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Space};

    const CARD: &str = "D074";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D074.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D074.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d074_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Food, 1)]);
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(definition.effects.len(), 1, "D074 carries one effect");

        let crate::cards::CardEffect::AfterTurnWoodPaidRefund {
            spaces,
            per,
            refund,
        } = &definition.effects[0]
        else {
            panic!("D074's effect is the turn-end wood rebate");
        };
        assert_eq!(*spaces, vec![Space::FarmExpansion], "農場拡充 only");
        assert_eq!(*per, 2, "the printed ratio is 2 wood paid");
        assert_eq!(*refund, 1, "…for 1 wood back, floored");

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D074 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "王家の木材");
        assert_eq!(spec["identity"]["name_en"], "Royal Wood");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "food", "amount": 1 }])
        );
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("D074 contract");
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
        for required in [
            "D074-farm-expansion-refund",
            "D074-improvement-build-refund",
            "D074-odd-wood-no-refund",
            "D074-no-upfront-discount",
        ] {
            assert!(contract.contains(&required), "{required} must stay");
        }
    }

    // Issue #3312 completion condition: the definition is auto-collected by
    // build.rs and registered exactly once.
    #[test]
    fn d074_is_collected_exactly_once_and_reaches_the_game_card_sets() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == CARD)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());

        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("D074 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Food, 1)]);
            assert_eq!(card.points, 0);
        }

        let registry = crate::registry::build_default_registry().expect("default registry");
        assert!(
            registry.get_by_external(CARD).is_some(),
            "D074 must stay catalogued in the default registry"
        );
        // D-deck cards stay out of the verified A/B preset.
        let preset = crate::cards::verified_basic_card_set(2).expect("two-player preset");
        assert!(preset.definition(CARD).is_none());
    }

    // ---------------- fixtures ----------------

    fn inert_pad(id: String, kind: CardKind) -> CardDefinition {
        CardDefinition {
            id,
            kind,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
        }
    }

    /// A synthetic minor whose printed cost is `wood` wood: the contract's
    /// improvement-build stand-in (a `wood:3` and a `wood:1` option).
    fn wood_minor(id: &str, wood: u32) -> CardDefinition {
        CardDefinition {
            id: id.to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, wood)],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
        }
    }

    fn dealt_game() -> Game {
        let mut definitions = vec![
            card_definition(),
            wood_minor("D074W3", 3),
            crate::cards::per_card_generated::d024::card_definition(),
            crate::cards::per_card_generated::b075::card_definition(),
            wood_option_minor("D074OPT"),
            CardDefinition {
                post_play: PostPlayDestination::LeftNeighborHand,
                ..wood_minor("D074LEFT", 2)
            },
            wood_minor("D074W1", 1),
        ];
        for i in 0..16 {
            definitions.push(inert_pad(format!("PAD_OCC_{i}"), CardKind::Occupation));
            definitions.push(inert_pad(
                format!("PAD_MIN_{i}"),
                CardKind::MinorImprovement,
            ));
        }
        let mut seat0_hand = vec![
            "D074W3".to_owned(),
            "D074W1".to_owned(),
            "D074OPT".to_owned(),
            "D074LEFT".to_owned(),
            CARD.to_owned(),
        ];
        for i in 0..2 {
            seat0_hand.push(format!("PAD_MIN_{i}"));
        }
        for i in 0..7 {
            seat0_hand.push(format!("PAD_OCC_{i}"));
        }
        let mut seat1_hand: Vec<String> = (5..12).map(|i| format!("PAD_MIN_{i}")).collect();
        seat1_hand.extend((7..14).map(|i| format!("PAD_OCC_{i}")));
        assert_eq!(seat0_hand.len(), 14, "7 occupations + 7 minors");
        assert_eq!(seat1_hand.len(), 14, "7 occupations + 7 minors");
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 74,
                additional_action_space_enabled: false,
            },
            CardSet { definitions },
            vec![seat0_hand, seat1_hand],
            0,
        )
        .expect("padded D074 game setup")
    }

    fn padded_d074_game() -> (Game, usize) {
        let mut game = dealt_game();
        game.cards.hands[0].retain(|id| id != CARD);
        game.public.players[0].played_cards.push(CARD.to_owned());
        game.public.players[0].card_points += card_definition().points;
        (game, 0)
    }

    fn farm_expansion(rooms: &[usize], stables: &[usize]) -> Action {
        Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: rooms.to_vec(),
                stables: stables.to_vec(),
            },
        }
    }

    /// A legal room site from the engine's own hints (adjacent to the
    /// starting room at cell 0).
    fn room_site(game: &Game) -> usize {
        game.detail_hints(Space::FarmExpansion)
            .room_cells
            .first()
            .copied()
            .expect("a legal room site")
    }

    /// An empty stable site distinct from `room`.
    fn stable_site(game: &Game, room: usize) -> usize {
        game.detail_hints(Space::FarmExpansion)
            .stable_cells
            .iter()
            .copied()
            .find(|&cell| cell != room)
            .expect("a legal stable site")
    }

    // ---------------- contract behaviour ----------------

    /// Contract `D074-farm-expansion-refund`: 4 wood paid on Farm Expansion
    /// (two stables) refunds floor(4/2) = 2 wood at the end of the turn.
    #[test]
    fn d074_contract_farm_expansion_refund() {
        let (mut game, p0) = padded_d074_game();
        game.public.players[p0].supply.wood = 4;
        game.apply(farm_expansion(&[], &[1, 2]))
            .expect("two stables for 4 wood");
        let p = &game.public.players[p0];
        assert_eq!(p.occupied_stables(), 2, "both stables were built");
        assert_eq!(p.supply.wood, 2, "4 paid, floor(4/2) = 2 refunded");
        assert!(game.validate().is_ok(), "state stays valid");
    }

    /// Contract `D074-improvement-build-refund`: 3 wood paid to build an
    /// improvement (the synthetic 3-wood minor at the Meeting Place)
    /// refunds floor(3/2) = 1 wood.
    #[test]
    fn d074_contract_improvement_build_refund() {
        let (mut game, p0) = padded_d074_game();
        game.public.players[p0].supply.wood = 3;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "D074W3".to_owned(),
            },
        })
        .expect("the 3-wood minor must be playable");
        let p = &game.public.players[p0];
        assert!(p.played_cards.iter().any(|id| id == "D074W3"));
        assert_eq!(p.supply.wood, 1, "3 paid, floor(3/2) = 1 refunded");
        assert!(game.validate().is_ok(), "state stays valid");
    }

    /// Contract `D074-odd-wood-no-refund`: 1 wood paid refunds nothing
    /// (floor(1/2) = 0).
    #[test]
    fn d074_contract_odd_wood_no_refund() {
        let (mut game, p0) = padded_d074_game();
        game.public.players[p0].supply.wood = 1;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "D074W1".to_owned(),
            },
        })
        .expect("the 1-wood minor must be playable");
        let p = &game.public.players[p0];
        assert!(p.played_cards.iter().any(|id| id == "D074W1"));
        assert_eq!(p.supply.wood, 0, "1 paid, floor(1/2) = 0 refunded");
        assert!(game.validate().is_ok(), "state stays valid");
    }

    /// Contract `D074-no-upfront-discount`: 4 wood + 2 reed cannot start the
    /// 5-wood wooden room — D074 refunds after the action, it never
    /// discounts the price. The control half shows the same room building
    /// with 5 wood + 2 reed and the rebate arriving afterwards
    /// (floor(5/2) = 2), i.e. the full price is paid up front.
    #[test]
    fn d074_contract_no_upfront_discount() {
        let (mut game, p0) = padded_d074_game();
        game.public.players[p0].supply.wood = 4;
        game.public.players[p0].supply.reed = 2;
        let room = room_site(&game);
        assert!(
            game.apply(farm_expansion(&[room], &[])).is_err(),
            "4 wood must not build the 5-wood room: no upfront discount"
        );
        let p = &game.public.players[p0];
        assert_eq!(p.supply.wood, 4, "a failed action pays nothing");
        assert_eq!(p.rooms(), 2, "no room was built");

        let (mut game, p0) = padded_d074_game();
        game.public.players[p0].supply.wood = 5;
        game.public.players[p0].supply.reed = 2;
        let room = room_site(&game);
        game.apply(farm_expansion(&[room], &[]))
            .expect("5 wood + 2 reed build the room");
        let p = &game.public.players[p0];
        assert_eq!(p.rooms(), 3, "the room is built at the full price");
        assert_eq!(p.supply.wood, 2, "5 paid, floor(5/2) = 2 refunded");
        assert_eq!(p.supply.reed, 0, "the reed is paid in full, no reed refund");
        assert!(game.validate().is_ok(), "state stays valid");
    }

    /// One room (5 wood) plus one stable (2 wood) in the same Farm
    /// Expansion combine into a single floor: floor(7/2) = 3 wood back
    /// (docs/rule-decisions.md §4 複合合算).
    #[test]
    fn d074_combines_room_and_stable_wood_in_one_floor() {
        let (mut game, p0) = padded_d074_game();
        game.public.players[p0].supply.wood = 7;
        game.public.players[p0].supply.reed = 2;
        let room = room_site(&game);
        let stable = stable_site(&game, room);
        game.apply(farm_expansion(&[room], &[stable]))
            .expect("room + stable for 7 wood");
        let p = &game.public.players[p0];
        assert_eq!(p.rooms(), 3, "the room was built");
        assert_eq!(p.occupied_stables(), 1, "the stable was built");
        assert_eq!(p.supply.wood, 3, "7 paid, floor(7/2) = 3 refunded");
        assert!(game.validate().is_ok(), "state stays valid");
    }

    /// A turn without a qualifying action (Day Laborer) pays no rebate.
    #[test]
    fn d074_grants_nothing_without_a_qualifying_action() {
        let (mut game, p0) = padded_d074_game();
        game.public.players[p0].supply.wood = 4;
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("inert turn");
        assert_eq!(
            game.public.players[p0].supply.wood, 4,
            "no Farm Expansion, no improvement build: no rebate"
        );
        assert!(game.validate().is_ok(), "state stays valid");
    }

    /// The refund belongs to the card owner's own turns only: another
    /// player's qualifying Farm Expansion grants D074's owner nothing.
    #[test]
    fn d074_refund_is_owner_only() {
        let (mut game, p0) = padded_d074_game();
        assert_eq!(p0, 0, "seat 0 owns D074");
        game.public.players[0].supply.wood = 0;
        game.public.players[1].supply.wood = 4;
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("seat 0's inert turn");
        assert_eq!(game.public.active_player, 1, "seat 1 moves next");
        game.apply(farm_expansion(&[], &[1, 2]))
            .expect("seat 1 builds two stables");
        assert_eq!(
            game.public.players[0].supply.wood, 0,
            "another player's qualifying turn grants the owner nothing"
        );
        assert_eq!(
            game.public.players[1].supply.wood, 0,
            "seat 1 paid 4 wood and owns no D074"
        );
        assert!(game.validate().is_ok(), "state stays valid");
    }

    fn reservation_game() -> Game {
        let mut definitions = vec![
            card_definition(),
            crate::cards::per_card_generated::e152::card_definition(),
            crate::cards::verified_round_start_cards()
                .into_iter()
                .find(|c| c.id == "B097")
                .unwrap(),
            crate::cards::verified_scoring_cards(4)
                .into_iter()
                .find(|c| c.id == "A032")
                .unwrap(),
        ];
        let mut hands = vec![Vec::<String>::new(); 4];
        hands[0].extend(["D074", "A032", "E152", "B097"].map(String::from));
        for (seat, hand) in hands.iter_mut().enumerate() {
            for i in hand.len() / 2..7 {
                for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
                    let id = format!("PAD_{seat}_{i}_{kind:?}");
                    definitions.push(inert_pad(id.clone(), kind));
                    hand.push(id);
                }
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 4,
                seed: 74,
                additional_action_space_enabled: false,
            },
            CardSet { definitions },
            hands,
            0,
        )
        .unwrap()
    }

    fn resolve_reserved_minor_and_place(game: &mut Game, before_work: bool) {
        let offer = game.pending().unwrap();
        assert_eq!(offer.player, 0);
        assert_eq!(offer.context["before_work_phase"] == true, before_work);
        let wood = game.public.players[0].supply.wood;
        game.resolve_pending_and_resume(crate::pending::PendingResolution::RoundSpace {
            entry: 0,
            detail: Some(Detail::PlayMinor {
                card_id: "A032".into(),
            }),
        })
        .unwrap();
        let owner = &game.public.players[0];
        assert!(owner.played_cards.iter().any(|id| id == "A032"));
        assert_eq!(owner.supply.wood, wood - 2);
        assert_eq!(owner.special_ops.d074_wood_paid_this_turn, 0);
        assert!(!owner.special_ops.d074_qualifying_this_turn);
        assert_eq!(game.public.active_player, 0);
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.wood, wood - 2);
    }

    #[test]
    fn scholar_reservation_is_outside_the_start_players_first_turn() {
        let mut game = reservation_game();
        game.cards.hands[0].retain(|id| id != "B097" && id != CARD);
        let owner = &mut game.public.players[0];
        owner.played_cards.push(CARD.to_owned());
        owner.played_cards.push("B097".to_owned());
        owner.house = crate::model::House::Stone;
        owner.supply.wood = 2;
        game.start_round().unwrap();
        let initial = game.clone();
        resolve_reserved_minor_and_place(&mut game, false);
        crate::engine::action_grant_tests::replay(initial, &game);
    }

    #[test]
    fn e152_before_work_payment_stays_out_of_first_turn_after_save_and_replay() {
        let mut game = reservation_game();
        let initial = game.clone();
        for (space, detail, second) in [
            (
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: CARD.into(),
                },
                Space::Forest,
            ),
            (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "E152".into(),
                },
                Space::DayLaborer,
            ),
        ] {
            game.apply(Action { space, detail }).unwrap();
            for space in [
                Space::ClayPit,
                Space::ReedBank,
                Space::GrainSeeds,
                second,
                Space::Fishing,
                Space::Grove,
                Space::Copse,
            ] {
                game.apply_with_decisions(Action {
                    space,
                    detail: Detail::None,
                })
                .unwrap();
            }
        }
        let mut loaded = Game::load_json(&game.save_json().unwrap()).unwrap();
        resolve_reserved_minor_and_place(&mut loaded, true);
        crate::engine::action_grant_tests::roundtrip(initial, &loaded);
    }

    fn buy_joinery(game: &mut Game) {
        game.public.players[0].supply.wood = 2;
        game.public.players[0].supply.stone = 2;
        crate::engine::buy_major_improvement(
            &mut game.public.players[0],
            &mut game.public.improvement_market,
            &mut game.delayed_well,
            &mut game.public.well_food_schedule,
            game.public.round,
            crate::model::Improvement::Joinery,
            &game.card_set.definitions,
        )
        .unwrap();
    }

    #[test]
    fn off_turn_purchase_does_not_reach_the_next_owner_turn() {
        let (mut game, _) = padded_d074_game();
        game.public.active_player = 1;
        buy_joinery(&mut game);
        for space in [Space::ClayPit, Space::GrainSeeds] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
            assert_eq!(game.public.players[0].supply.wood, 0);
            assert!(!game.public.players[0].special_ops.d074_qualifying_this_turn);
        }
    }

    #[test]
    fn final_turn_refund_precedes_harvest_preview_and_cannot_repeat() {
        let (mut game, _) = padded_d074_game();
        game.public.round = 4;
        game.public.workers_placed = game.public.work_quota.clone();
        buy_joinery(&mut game);
        let preview = game.clone().project_harvest_after_final_work(None).unwrap();
        assert_eq!(preview.players[0].supply.wood, 1);
        assert_eq!(game.public.players[0].supply.wood, 0);
        game.prepare_pre_harvest().unwrap();
        assert_eq!(game.public.players[0].supply.wood, 1);
        game.prepare_pre_harvest().unwrap();
        assert_eq!(game.public.players[0].supply.wood, 1);
    }

    #[test]
    fn purchase_after_returning_home_cannot_fund_a_later_turn() {
        let (mut game, _) = padded_d074_game();
        game.public.workers_placed = game.public.work_quota.clone();
        game.prepare_pre_harvest().unwrap();
        buy_joinery(&mut game);
        game.prepare_pre_harvest().unwrap();
        assert_eq!(game.public.players[0].supply.wood, 0);
        assert!(!game.public.players[0].special_ops.d074_qualifying_this_turn);
    }

    fn wood_option_minor(id: &str) -> CardDefinition {
        use crate::cards::{PlayCostAtom, PlayCostExpr};
        CardDefinition {
            id: id.to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![crate::cards::CardEffect::PlayCost {
                expr: PlayCostExpr::OneOf {
                    options: vec![
                        PlayCostExpr::Item {
                            item: PlayCostAtom::Good {
                                good: Good::Food,
                                amount: 1,
                            },
                        },
                        PlayCostExpr::Item {
                            item: PlayCostAtom::Good {
                                good: Good::Wood,
                                amount: 3,
                            },
                        },
                    ],
                },
            }],
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
        }
    }

    #[test]
    fn chosen_cost_and_pass_left_are_paid_before_settlement() {
        for (detail, expected) in [
            (
                Detail::PlayMinorCostOption {
                    card_id: "D074OPT".to_owned(),
                    cost_option: 1,
                },
                1,
            ),
            (
                Detail::PlayMinorCostOption {
                    card_id: "D074OPT".to_owned(),
                    cost_option: 0,
                },
                3,
            ),
            (
                Detail::PlayMinor {
                    card_id: "D074LEFT".to_owned(),
                },
                2,
            ),
        ] {
            let mut game = dealt_game();
            let initial = game.clone();
            let seat = 0;
            game.apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: CARD.into(),
                },
            })
            .unwrap();
            for space in [Space::ClayPit, Space::Forest, Space::ReedBank] {
                game.apply(Action {
                    space,
                    detail: Detail::None,
                })
                .unwrap();
            }
            assert_eq!(game.public.players[seat].supply.wood, 3);
            game.apply(Action {
                space: Space::MeetingPlace,
                detail,
            })
            .unwrap();
            assert_eq!(game.public.players[seat].supply.wood, expected);
            assert!(game.validate().is_ok());
            crate::engine::action_grant_tests::roundtrip(initial, &game);
        }
    }

    #[test]
    fn d074_simultaneous_minor_payments_replay_from_four_person_fixture() {
        use crate::engine::{AnytimePayload, FreeAction};

        let (mut game, seat) = padded_d074_game();
        game.cards.undealt.retain(|id| id != "D024");
        game.public.players[seat].played_cards.push("D024".into());
        for player in &mut game.public.players {
            player.family = 4;
        }
        game.start_round().unwrap();
        game.public.players[seat].supply.wood = 4;
        let initial = game.clone();
        for space in [
            Space::DayLaborer,
            Space::ClayPit,
            Space::GrainSeeds,
            Space::ReedBank,
        ] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        game.apply_free(
            seat,
            FreeAction::CardAnytime {
                card_id: "D024".into(),
                effect_index: 0,
                payload: AnytimePayload::Simple,
            },
        )
        .unwrap();
        let play = |id: &str| Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: id.into(),
            },
        };
        game.apply(play("D074W3")).unwrap();
        assert_eq!(game.public.players[seat].supply.wood, 1);
        game.apply(play("D074W1")).unwrap();
        assert_eq!(game.public.players[seat].supply.wood, 2);
        crate::engine::action_grant_tests::replay(initial, &game);
    }

    #[test]
    fn pre_payment_wood_is_part_of_the_paid_cost() {
        let (mut game, seat) = padded_d074_game();
        game.cards.undealt.retain(|id| id != "B075");
        game.public.players[seat].played_cards.push("B075".into());
        game.public.players[seat].supply.wood = 1;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "D074LEFT".into(),
            },
        })
        .unwrap();
        assert_eq!(game.public.players[seat].supply.wood, 1);
    }

    #[test]
    fn saved_receipt_combines_odd_payments_and_settles_once() {
        let (mut game, seat) = padded_d074_game();
        let p = &mut game.public.players[seat];
        p.supply.wood = 1;
        record_payment(p, 1);
        let saved = serde_json::to_string(&p.special_ops).unwrap();
        p.special_ops = serde_json::from_str(&saved).unwrap();
        p.supply.wood = 0;
        record_payment(p, 1);
        assert_eq!(settle_d074(p), 1);
        assert_eq!(settle_d074(p), 0);
        assert_eq!(p.supply.wood, 1);
    }
}
