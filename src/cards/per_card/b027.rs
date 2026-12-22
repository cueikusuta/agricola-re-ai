// B027 工具箱 (Toolbox) - per-card definition (Issue #2878, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::{Good, Improvement};

/// Returns the CardDefinition for B027 工具箱 (Toolbox).
///
/// Minor improvement, cost 1 wood, 0 printed points, no prerequisite
/// (ledger `data/bga-card-base-ledger.csv` row B027; printed body:
/// 「労働フェイズに部屋か、厩か、柵を1つ以上建設するたびにその手番の後で、
/// 大きい進歩の『家具製作所』『製陶所』『カゴ製作所』のうち1つを建設できる。」).
///
/// After each of the owner's own work-phase turns in which at least one
/// room, stable, or fence was built, the owner MAY build one of the three
/// printed named majors — Joinery / Pottery / Basketmaker's Workshop — from
/// the improvement market at its normal cost. One qualifying turn grants
/// exactly one optional build (`frequency: every_use`), never one per built
/// piece: the build condition is judged per action from the pre-action
/// player snapshot the after-worker dispatcher threads
/// (`PhaseTriggerData::previous_player`) with the shared
/// `Player::built_room_stable_or_fence_since` diff (rooms / occupied
/// stables / built fence edges each only grow within one action), and a
/// missing snapshot fails closed (the B015 guard). Renovations keep all
/// three counters unchanged, so a renovation alone never triggers.
///
/// The granted build rides the shared `PendingKind::MajorOrMinorImprovementAction`
/// decision (the A095 釣り師 executor) narrowed to the named majors: only the
/// printed majors still standing in the market and affordable right now are
/// offered (an action offer lists only performable candidates, the
/// A023/A095 precedent), the purchase re-resolves the market entry by its
/// stable ID and pays the printed cost (`PurchaseMode::Pay`), and the
/// printed できる makes the offer declinable. With no legal candidate (or on
/// the headless one-shot path) the offer resolves without pausing.
///
/// Spec: data/bga-card-specs/B027.json, test contract:
/// data/bga-card-tests/B027.json. The ledger keeps
/// `implementation_status: not_started` for this wave and the spec JSON
/// must match the ledger (`scripts/validate_bga_card_specs.py`), so the
/// status flip is left to the batch step that owns the ledger CSV.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B027".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![CardEffect::AfterWorkerBuildGrantNamedMajorImprovement {
            allowed: [
                Improvement::Joinery,
                Improvement::Pottery,
                Improvement::Basketry,
            ],
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        can_play, card_set_for_game, CardEffect, CardKind, CardSet, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Improvement, Player, RoundCard, Space, Tile};
    use crate::pending::{MajorOrMinorOption, PendingKind, PendingResolution, Transition};

    const CARD: &str = "B027";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B027.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B027.json"
    ));

    fn named_majors() -> [Improvement; 3] {
        [
            Improvement::Joinery,
            Improvement::Pottery,
            Improvement::Basketry,
        ]
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn b027_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "B027");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 1)]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::AfterWorkerBuildGrantNamedMajorImprovement { allowed }] => {
                assert_eq!(*allowed, named_majors());
            }
            other => panic!("unexpected B027 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B027 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "工具箱");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "wood", "amount": 1 }])
        );
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_own_turn");
        assert_eq!(effect["conditions"][0]["predicate"], "phase_is");
        assert_eq!(effect["conditions"][0]["params"]["phase"], "work");
        assert_eq!(effect["conditions"][1]["predicate"], "built_this_turn");
        assert_eq!(
            effect["conditions"][1]["params"]["kinds"],
            serde_json::json!(["room", "stable", "fence"])
        );
        assert_eq!(effect["conditions"][1]["params"]["minimum"], 1);
        assert_eq!(effect["steps"][0]["operation"], "other");
        assert_eq!(effect["steps"][0]["target"], "owner");
        assert_eq!(
            effect["steps"][0]["params"]["kind"],
            "build_major_improvement"
        );
        assert_eq!(
            effect["steps"][0]["params"]["options"],
            serde_json::json!(["joinery", "pottery", "basketmakers_workshop"])
        );
        assert_eq!(effect["steps"][0]["params"]["amount"], 1);
        assert_eq!(effect["steps"][0]["params"]["pay_normal_cost"], true);
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["decision_owner"], "owner");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("B027 contract");
        let cases: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(cases, vec!["B027-major-improvement"]);
    }

    #[test]
    fn b027_is_collected_into_the_game_card_set() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which the band pool chains: the
        // registered game set must therefore contain B027 at every count.
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("B027 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Wood, 1)]);
            assert_eq!(card.points, 0);
        }
    }

    /// The printed cost is 1 wood: the play is affordable with it and
    /// refused without it.
    #[test]
    fn b027_play_cost_is_one_wood() {
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let card = set.definition(CARD).unwrap();
        let mut player = Player::new(0, 0);
        player.supply.wood = 1;
        assert!(can_play(&set, card, &player, 5, 0), "1 wood pays the cost");
        player.supply.wood = 0;
        assert!(
            !can_play(&set, card, &player, 5, 0),
            "without wood the play is illegal"
        );
    }

    // ---------------- play path ----------------

    /// A 2-player game from the full catalog with B027 already in seat 0's
    /// played area and seat 0 to move (contract `effect_only`; the printed
    /// play has no on-play decision, so the fixture stages it directly).
    /// Fencing is swapped into the revealed round card so the fence action
    /// below is legal at round 1, keeping `revealed.len() == round` and the
    /// round-deck union intact the same way the A073 fixture does.
    fn game_with_b027_played() -> Game {
        let cards = card_set_for_game(2, true);
        assert!(
            cards.definition(CARD).is_some(),
            "B027 must join the 2-player pool"
        );
        let mut hands = vec![Vec::new(), Vec::new()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut source = cards
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != CARD);
            for hand in hands.iter_mut() {
                hand.extend(source.by_ref().take(7).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            cards,
            hands,
            0,
        )
        .expect("game setup");
        assert_eq!(game.public.active_player, 0, "seat 0 must start");
        game.public.players[0].played_cards.push(CARD.to_owned());
        if !game.public.revealed.contains(&RoundCard::Fencing) {
            if let Some(pos) = game
                .hidden_round_deck
                .iter()
                .position(|card| *card == RoundCard::Fencing)
            {
                let displaced = game.public.revealed[0];
                game.public.revealed[0] = RoundCard::Fencing;
                game.hidden_round_deck[pos] = displaced;
            }
        }
        game
    }

    /// The offered options of the pending B027 decision.
    fn pending_named_build_options(game: &Game, expected_space: Space) -> &[MajorOrMinorOption] {
        match &game
            .pending
            .as_ref()
            .expect("a decision must be pending")
            .kind
        {
            PendingKind::MajorOrMinorImprovementAction {
                source_card,
                options,
                trigger_space,
                declinable,
            } => {
                assert_eq!(source_card, CARD);
                assert!(declinable, "the printed できる makes the offer optional");
                assert_eq!(*trigger_space, expected_space);
                options
            }
            other => panic!("expected the B027 decision, got {other:?}"),
        }
    }

    /// Contract B027-major-improvement: a turn that built rooms pauses with
    /// exactly ONE optional named-major offer (two rooms are still one
    /// grant); accepting it builds Joinery at its printed cost, declining
    /// changes nothing.
    #[test]
    fn b027_room_build_offers_one_optional_named_major_build() {
        let mut game = game_with_b027_played();
        // Two wooden rooms (5 wood + 2 reed each) plus Joinery (wood 2 +
        // stone 2) and Pottery (clay 2 + stone 2); reed runs out so the
        // reed-2 Basketry must NOT be offered.
        let player = &mut game.public.players[0];
        player.supply.wood = 13;
        player.supply.reed = 4;
        player.supply.clay = 2;
        player.supply.stone = 2;
        let transition = game
            .apply_with_decisions(Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![1, 6],
                    stables: vec![],
                },
            })
            .expect("two-room build");
        let Transition::Paused(_) = transition else {
            panic!("B027 must pause with the named-major offer: {transition:?}");
        };
        assert_eq!(game.public.players[0].rooms(), 4, "two rooms built");
        // The build itself resolved before the offer paused; nothing is paid
        // for the granted build while the decision is pending.
        assert_eq!(game.public.players[0].supply.wood, 3, "10 wood for rooms");
        assert_eq!(game.public.players[0].supply.reed, 0, "4 reed for rooms");
        let options = pending_named_build_options(&game, Space::FarmExpansion);
        assert_eq!(options.len(), 2, "Joinery and Pottery are performable");
        match &options[0] {
            MajorOrMinorOption::Major {
                improvement_id,
                cost,
            } => {
                assert_eq!(improvement_id, "Joinery");
                assert_eq!(
                    cost.get(&Good::Wood).copied(),
                    Some(2),
                    "the offered Joinery carries its printed wood 2"
                );
                assert_eq!(cost.get(&Good::Stone).copied(), Some(2));
            }
            other => panic!("first option must be a major, got {other:?}"),
        }
        match &options[1] {
            MajorOrMinorOption::Major { improvement_id, .. } => {
                assert_eq!(improvement_id, "Pottery");
            }
            other => panic!("second option must be a major, got {other:?}"),
        }

        // Declining the optional offer leaves the board and market unchanged.
        let mut declined = game.clone();
        assert_eq!(
            declined
                .resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
                    option: None,
                })
                .expect("declining the optional offer"),
            Transition::Completed
        );
        assert!(!declined.has_pending(), "the decision is consumed");
        assert_eq!(declined.public.players[0].supply.wood, 3);
        assert_eq!(declined.public.players[0].supply.stone, 2);
        assert!(
            declined
                .public
                .improvement_market
                .contains(&Improvement::Joinery),
            "a declined offer must not remove the market entry"
        );
        assert!(declined.public.players[0].improvements.is_empty());

        // Accepting Joinery pays exactly its printed cost and removes it
        // from the market.
        let mut accepted = game;
        assert_eq!(
            accepted
                .resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
                    option: Some(0),
                })
                .expect("accepting the offered Joinery"),
            Transition::Completed
        );
        assert!(!accepted.has_pending(), "no further decision may follow");
        assert_eq!(
            accepted.public.players[0].supply.wood, 1,
            "Joinery's printed wood 2 is paid"
        );
        assert_eq!(accepted.public.players[0].supply.stone, 0);
        assert!(
            !accepted
                .public
                .improvement_market
                .contains(&Improvement::Joinery),
            "the built Joinery leaves the market"
        );
        assert!(accepted.public.players[0]
            .improvements
            .contains(&Improvement::Joinery));
    }

    /// A turn with no build (day laborer) never opens the offer, and the
    /// owner's own plow does not count as a build either.
    #[test]
    fn b027_turn_without_build_grants_nothing() {
        let mut game = game_with_b027_played();
        let transition = game
            .apply_with_decisions(Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            })
            .expect("day laborer placement");
        assert_eq!(transition, Transition::Completed);
        assert!(!game.has_pending(), "no build, no offer");
    }

    /// A fence build is one of the printed triggers: fencing a one-cell
    /// pasture pauses with the offer (several fence pieces in one action
    /// are still one grant), and accepting Basketry — the reed converter —
    /// pays its printed reed 2 + stone 2.
    #[test]
    fn b027_fence_build_offers_the_named_major_build() {
        let mut game = game_with_b027_played();
        // An interior one-cell pasture costs its 4 fence edges (cell 7 has
        // no board edge and no house neighbour), leaving 1 wood — too little
        // for the wood-2 Joinery — plus Basketry (reed 2 + stone 2).
        let player = &mut game.public.players[0];
        player.supply.wood = 5;
        player.supply.reed = 2;
        player.supply.stone = 2;
        let transition = game
            .apply_with_decisions(Action {
                space: Space::Fencing,
                detail: Detail::Fence {
                    pastures: vec![vec![7]],
                },
            })
            .expect("one-cell fence placement");
        let Transition::Paused(_) = transition else {
            panic!("B027 must pause after the fence build: {transition:?}");
        };
        assert!(
            !game.public.players[0].fences.is_empty(),
            "the pasture is fenced"
        );
        let options = pending_named_build_options(&game, Space::Fencing);
        let basketry_position = options
            .iter()
            .position(|option| {
                matches!(
                    option,
                    MajorOrMinorOption::Major {
                        improvement_id,
                        ..
                    } if improvement_id == "Basketry"
                )
            })
            .expect("the affordable Basketry must be offered");
        // Pottery is not performable (no clay), Joinery needs wood 2 but
        // only 1 remains after the fence: exactly one option is offered.
        assert_eq!(options.len(), 1, "only Basketry is performable");

        let mut accepted = game;
        assert_eq!(
            accepted
                .resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
                    option: Some(basketry_position),
                })
                .expect("accepting the offered Basketry"),
            Transition::Completed
        );
        assert!(!accepted.has_pending());
        assert_eq!(
            accepted.public.players[0].supply.reed, 0,
            "Basketry's printed reed 2 is paid"
        );
        assert_eq!(accepted.public.players[0].supply.stone, 0);
        assert!(accepted.public.players[0]
            .improvements
            .contains(&Improvement::Basketry));
    }

    /// A stable-only build is one of the printed triggers: building one
    /// stable through 増築 pauses with the offer.
    #[test]
    fn b027_stable_build_offers_the_named_major_build() {
        let mut game = game_with_b027_played();
        // Stable 2 wood plus Joinery wood 2 + stone 2.
        let player = &mut game.public.players[0];
        player.supply.wood = 5;
        player.supply.stone = 2;
        let site = (0..game.public.players[0].farm.len())
            .find(|&i| {
                game.public.players[0].farm[i].tile == Tile::Empty
                    && !game.public.players[0].farm[i].stable
            })
            .expect("an empty stable site exists on a fresh farm");
        let transition = game
            .apply_with_decisions(Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![],
                    stables: vec![site],
                },
            })
            .expect("stable build");
        let Transition::Paused(_) = transition else {
            panic!("B027 must pause after the stable build: {transition:?}");
        };
        assert!(game.public.players[0].farm[site].stable);
        let options = pending_named_build_options(&game, Space::FarmExpansion);
        assert_eq!(options.len(), 1, "only Joinery is performable");
        match &options[0] {
            MajorOrMinorOption::Major {
                improvement_id,
                cost,
            } => {
                assert_eq!(improvement_id, "Joinery");
                assert_eq!(cost.get(&Good::Wood).copied(), Some(2));
                assert_eq!(cost.get(&Good::Stone).copied(), Some(2));
            }
            other => panic!("the option must be a major, got {other:?}"),
        }
    }

    /// With none of the named majors performable (no stone here, so even
    /// the affordable building resources cannot pay any converter), the
    /// qualifying build resolves without a decision (A023/A095 precedent:
    /// an action offer lists only performable candidates).
    #[test]
    fn b027_offer_is_not_opened_when_no_named_major_is_performable() {
        let mut game = game_with_b027_played();
        let player = &mut game.public.players[0];
        player.supply.wood = 7;
        player.supply.reed = 2;
        player.supply.stone = 0;
        let transition = game
            .apply_with_decisions(Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![1],
                    stables: vec![],
                },
            })
            .expect("one-room build");
        assert_eq!(transition, Transition::Completed);
        assert!(!game.has_pending(), "no performable candidate, no offer");
        assert_eq!(game.public.players[0].rooms(), 3, "the room was built");
    }

    /// The offer only names majors still standing in the market: with all
    /// three converters already taken, even an affordable build grants
    /// nothing.
    #[test]
    fn b027_offer_is_not_opened_when_named_majors_left_the_market() {
        let mut game = game_with_b027_played();
        game.public
            .improvement_market
            .retain(|improvement| !named_majors().contains(improvement));
        let player = &mut game.public.players[0];
        player.supply.wood = 7;
        player.supply.reed = 2;
        player.supply.clay = 2;
        player.supply.stone = 2;
        let transition = game
            .apply_with_decisions(Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![1],
                    stables: vec![],
                },
            })
            .expect("one-room build");
        assert_eq!(transition, Transition::Completed);
        assert!(!game.has_pending(), "no market entry, no offer");
    }

    /// Another player's build never opens the owner's offer: seat 1's
    /// after-worker scan does not own B027.
    #[test]
    fn b027_other_players_build_grants_nothing() {
        let mut game = game_with_b027_played();
        // Neutral seat-0 placement so the turn reaches seat 1.
        game.apply_with_decisions(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("seat 0 day laborer");
        let player = &mut game.public.players[1];
        player.supply.wood = 8;
        player.supply.reed = 2;
        player.supply.stone = 2;
        let transition = game
            .apply_with_decisions(Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![1],
                    stables: vec![],
                },
            })
            .expect("seat 1 one-room build");
        assert_eq!(transition, Transition::Completed);
        assert!(!game.has_pending(), "another seat's build never offers");
        assert_eq!(game.public.players[1].rooms(), 3);
        assert!(game.public.players[0].improvements.is_empty());
    }

    /// The headless one-shot apply cannot represent the pause, so the
    /// optional offer resolves without a decision instead of stalling the
    /// trajectory (E115/B016/A073 precedent).
    #[test]
    fn b027_headless_apply_resolves_without_pausing() {
        let mut game = game_with_b027_played();
        let player = &mut game.public.players[0];
        player.supply.wood = 13;
        player.supply.reed = 4;
        player.supply.clay = 2;
        player.supply.stone = 2;
        game.apply(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![1, 6],
                stables: vec![],
            },
        })
        .expect("two-room build");
        assert!(!game.has_pending(), "headless path never stalls");
        assert_eq!(game.public.players[0].rooms(), 4);
        assert!(
            game.public.players[0].improvements.is_empty(),
            "the offered build is not auto-taken"
        );
        assert!(
            game.public
                .improvement_market
                .contains(&Improvement::Joinery),
            "the offered build is not auto-taken"
        );
    }

    /// The shared trigger predicate counts only real constructions: a
    /// renovation that changes no room/stable/fence counter and fence
    /// pieces merely paid to cards do not qualify.
    #[test]
    fn b027_trigger_predicate_counts_only_real_constructions() {
        let before = Player::new(0, 0);
        let after = before.clone();
        assert!(
            !after.built_room_stable_or_fence_since(&before),
            "no difference, no trigger"
        );

        // A room build.
        let mut after = before.clone();
        after.farm[1].tile = Tile::Room;
        assert!(after.built_room_stable_or_fence_since(&before));

        // A stable build.
        let mut after = before.clone();
        after.farm[1].stable = true;
        assert!(after.built_room_stable_or_fence_since(&before));

        // A fence build (one new edge).
        let mut after = before.clone();
        after.fences.insert((0, 1));
        assert!(after.built_room_stable_or_fence_since(&before));

        // Fence pieces paid to a card build nothing: `fences_paid` growth
        // alone must not trigger.
        let mut after = before.clone();
        after.fences_paid = 1;
        assert!(!after.built_room_stable_or_fence_since(&before));
    }
}
