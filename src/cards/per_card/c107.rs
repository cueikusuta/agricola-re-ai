// C107 パン職人 (Baker) - per-card definition.
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Occupation, no cost, no prerequisites, 0 printed points (ledger
// `data/bga-card-base-ledger.csv` row C107; spec
// `data/bga-card-specs/C107.json`, review `bga_checked` with no unresolved
// fields; printed body in my own words: when this card is played and at the
// start of each feeding phase, the owner may take a Bake Bread action).
//
// Two effects, one per printed window:
// 1. On play — `CardEffect::OnPlayBakeBread`. `dispatch_play`'s dedicated
//    scan of the newly played card stamps the shared `PendingKind::BakeBread`
//    decision (the A024/B025 decision kind) while the shared
//    `engine::can_bake_bread` gate holds (grain in stock AND a baking
//    improvement); confirming bakes through `engine::bake_bread_max` and
//    declining is the printed "may". This is deliberately NOT B025's
//    `AfterOccupationBakeBread`: that variant fires for every later
//    occupation play, while C107 fires only for its own play.
// 2. Start of each feeding phase — `CardEffect::HarvestFeedingBakeBread`.
//    Plan-driven via `FeedingPlan::c107_bake_bread` (the A061 plan-field
//    pattern), executed once per harvest in `Game::finish_harvest_feeding`
//    after the field phase and before the feeding exchanges and the meal
//    payment, through the same `bake_bread_max` executor: one Bake Bread
//    action per harvest, but every grain in stock through every baking
//    improvement (cross-checked against the Agricola Norge Compendium
//    ruling for the E-deck reprint of this card: bake once each harvest at
//    the start of the feeding phase when a baking improvement is held, using
//    all ovens/improvements; on play, bake as an additional action).
//
// Test contract: data/bga-card-tests/C107.json (C107-normal: the on-play
// grant; C107-edge: declining the feeding-phase grant changes nothing).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};

/// Returns the CardDefinition for C107 パン職人 (Baker).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C107".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayBakeBread,
            CardEffect::HarvestFeedingBakeBread,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::breeding::BreedingPlan;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_c_cards,
        verified_basic_card_set, CardEffect, CardKind, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::harvest::FeedingPlan;
    use crate::model::{Config, Game, Good, Improvement, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    const CARD: &str = "C107";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C107.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C107.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn c107_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "C107");
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::OnPlayBakeBread, CardEffect::HarvestFeedingBakeBread] => {}
            other => panic!("unexpected C107 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C107 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "パン職人");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let on_play = &spec["effects"][0];
        assert_eq!(on_play["trigger"], "on_play");
        assert_eq!(on_play["steps"][0]["operation"], "grant_action");
        assert_eq!(on_play["steps"][0]["params"]["action"], "bake_bread");
        assert_eq!(on_play["optional"], true);
        assert_eq!(on_play["frequency"], "once_per_play");
        let feeding = &spec["effects"][1];
        assert_eq!(feeding["trigger"], "harvest_feeding");
        assert_eq!(feeding["steps"][0]["operation"], "grant_action");
        assert_eq!(feeding["steps"][0]["params"]["action"], "bake_bread");
        assert_eq!(feeding["optional"], true);
        assert_eq!(feeding["frequency"], "every_harvest");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("C107 contract");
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
        for required in ["C107-normal", "C107-edge"] {
            assert!(contract.contains(&required), "{required} must stay");
        }
    }

    #[test]
    fn c107_is_collected_into_the_game_card_set() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        assert!(verified_band_c_cards().iter().any(|card| card.id == CARD));
        assert!(verified_basic_card_set(2)
            .expect("two-player base set")
            .definition(CARD)
            .is_none());
        for players in 2..=4usize {
            let pool = card_set_for_game(players, true);
            let card = pool
                .definition(CARD)
                .unwrap_or_else(|| panic!("C107 must join the {players}-player pool"));
            assert_eq!(card.kind, CardKind::Occupation);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
        }
        assert!(crate::registry::build_default_registry()
            .expect("default registry builds")
            .get_by_external(CARD)
            .is_some());
    }

    // ---------------- on-play fixtures ----------------

    /// A 2-player game with explicit hands (7 occupations and 7 minors per
    /// seat, the hand-shape contract), C107 leading seat 0's occupations so
    /// the Lessons play below is seat 0's first (free) occupation.
    fn game_with_c107_in_hand() -> Game {
        let cards = card_set_for_game(2, true);
        assert!(
            cards.definition(CARD).is_some(),
            "C107 must join the 2-player pool"
        );
        let occupations: Vec<String> = cards
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != CARD)
            .map(|c| c.id.clone())
            .collect();
        let minors: Vec<String> = cards
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        assert!(
            occupations.len() >= 13 && minors.len() >= 14,
            "the pool must supply distinct hands for both seats"
        );
        let mut hand0_occ = vec![CARD.to_owned()];
        hand0_occ.extend(occupations[..6].iter().cloned());
        let hand0: Vec<String> = hand0_occ
            .into_iter()
            .chain(minors[..7].iter().cloned())
            .collect();
        let hand1: Vec<String> = occupations[6..13]
            .iter()
            .cloned()
            .chain(minors[7..14].iter().cloned())
            .collect();
        assert_eq!(hand0.len(), 14, "seat 0 needs 7 occupations + 7 minors");
        assert_eq!(hand1.len(), 14, "seat 1 needs 7 occupations + 7 minors");

        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 107,
                additional_action_space_enabled: false,
            },
            cards,
            vec![hand0, hand1],
            0,
        )
        .expect("game setup")
    }

    /// Equips `seat` for baking: `grain` grain in stock and a fireplace. A
    /// major improvement lives in exactly one place (the market starts with
    /// `Improvement::ALL`), so the fireplace is moved off the market.
    fn equip_baker(game: &mut Game, seat: usize, grain: u32) {
        let market = &mut game.public.improvement_market;
        let pos = market
            .iter()
            .position(|imp| *imp == Improvement::Fireplace2)
            .expect("Fireplace2 starts in the improvement market");
        market.remove(pos);
        let player = &mut game.public.players[seat];
        player.improvements.push(Improvement::Fireplace2);
        player.supply.set(Good::Grain, grain);
        player.supply.set(Good::Food, 0);
    }

    fn play_c107() -> Action {
        Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.to_owned(),
            },
        }
    }

    // ---------------- on-play behaviour ----------------

    /// Contract C107-normal: playing C107 while the owner can bake pauses
    /// with the shared BakeBread decision for C107; confirming performs the
    /// granted bake (every grain in stock, fireplace rate 2 food per grain).
    #[test]
    fn c107_on_play_offers_the_bake_and_confirming_bakes_all_grain() {
        let mut game = game_with_c107_in_hand();
        equip_baker(&mut game, 0, 2);

        let tr = game
            .apply_with_decisions(play_c107())
            .expect("C107 playable from Lessons");
        let pending = match tr {
            Transition::Paused(pending) => pending,
            other => panic!("C107 must offer the on-play bake decision, got {other:?}"),
        };
        assert_eq!(pending.player, 0, "the offer goes to C107's owner");
        assert!(
            matches!(
                &pending.kind,
                PendingKind::BakeBread { source_card, .. } if source_card == CARD
            ),
            "unexpected pending kind: {:?}",
            pending.kind
        );
        assert!(
            matches!(
                &pending.kind,
                PendingKind::BakeBread { trigger_space, .. } if *trigger_space == Space::Lessons
            ),
            "C107's bake must carry the Lessons trigger space"
        );
        assert!(
            game.public.players[0].played_cards.iter().any(|id| id == CARD),
            "C107 sits in the played area"
        );
        let food_before = game.public.players[0].supply.food;

        game.resolve_pending_and_resume(PendingResolution::BakeBread { confirmed: true })
            .expect("resolve the granted bake");
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.grain, 0, "the granted bake uses every grain");
        assert_eq!(
            owner.supply.food,
            food_before + 4,
            "fireplace bake: 2 grain -> 4 food"
        );
    }

    /// Declining the on-play offer is the printed "may": nothing is baked
    /// and no resource moves.
    #[test]
    fn c107_on_play_declining_the_bake_keeps_food_and_grain() {
        let mut game = game_with_c107_in_hand();
        equip_baker(&mut game, 0, 2);

        let tr = game
            .apply_with_decisions(play_c107())
            .expect("C107 playable from Lessons");
        assert!(
            matches!(&tr, Transition::Paused(p) if p.player == 0),
            "the on-play bake offer must go to seat 0, got {tr:?}"
        );
        let food_before = game.public.players[0].supply.food;

        game.resolve_pending_and_resume(PendingResolution::BakeBread { confirmed: false })
            .expect("decline the granted bake");
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.grain, 2, "declining keeps the grain");
        assert_eq!(owner.supply.food, food_before, "declining gains nothing");
    }

    /// Without grain the grant never pauses: the shared can_bake_bread gate
    /// keeps the decision meaningful (the printed "may" cannot bake either).
    #[test]
    fn c107_on_play_does_not_offer_without_grain() {
        let mut game = game_with_c107_in_hand();
        equip_baker(&mut game, 0, 0);

        let tr = game
            .apply_with_decisions(play_c107())
            .expect("C107 playable from Lessons");
        assert!(
            matches!(tr, Transition::Completed),
            "no bake offer without grain, got {tr:?}"
        );
        assert!(game.pending.is_none());
        assert!(game.public.players[0].played_cards.iter().any(|id| id == CARD));
    }

    /// Without a baking improvement the Bake Bread action itself is
    /// impossible, so the on-play grant offers nothing.
    #[test]
    fn c107_on_play_does_not_offer_without_a_baking_improvement() {
        let mut game = game_with_c107_in_hand();
        game.public.players[0].supply.set(Good::Grain, 2);
        game.public.players[0].supply.set(Good::Food, 0);

        let tr = game
            .apply_with_decisions(play_c107())
            .expect("C107 playable from Lessons");
        assert!(
            matches!(tr, Transition::Completed),
            "no bake offer without a baking improvement, got {tr:?}"
        );
        assert!(game.pending.is_none());
        assert_eq!(game.public.players[0].supply.grain, 2, "no bake occurred");
    }

    #[test]
    fn c107_real_on_play_bake_accepts_only_a060_after_returning_fireplace() {
        let set = card_set_for_game(2, true);
        let featured = [CARD, "A060"];
        let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut deck = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
            for (seat, hand) in hands.iter_mut().enumerate() {
                let reserved = usize::from(seat == 0);
                hand.extend(deck.by_ref().take(7 - reserved).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 107,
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
        let buy = || Detail::Buy {
            improvement: Improvement::Fireplace2,
            instant_bake: 0,
        };
        let minor = || Detail::PlayMinor {
            card_id: "A060".into(),
        };
        work(&mut game, 0, Space::GrainSeeds, Detail::None);
        work(&mut game, 1, Space::Forest, Detail::None);
        work(&mut game, 0, Space::ClayPit, Detail::None);
        work(&mut game, 1, Space::ReedBank, Detail::None);
        work(&mut game, 0, Space::ClayPit, Detail::None);
        work(&mut game, 1, Space::Forest, Detail::None);
        work(&mut game, 0, Space::Fishing, Detail::None);
        work(&mut game, 1, Space::ReedBank, Detail::None);
        assert_eq!(game.public.round, 3);
        let fireplace_bought = game.legal_spaces().contains(&Space::MajorImprovement);
        if fireplace_bought {
            work(&mut game, 0, Space::MajorImprovement, buy());
        } else {
            work(&mut game, 0, Space::Fishing, Detail::None);
        }
        work(&mut game, 1, Space::Forest, Detail::None);
        work(&mut game, 0, Space::GrainSeeds, Detail::None);
        work(&mut game, 1, Space::ReedBank, Detail::None);
        assert_eq!(game.public.round, 4);
        if fireplace_bought {
            work(&mut game, 0, Space::MeetingPlace, minor());
            work(&mut game, 1, Space::Forest, Detail::None);
        } else {
            work(&mut game, 0, Space::MajorImprovement, buy());
            work(&mut game, 1, Space::Forest, Detail::None);
            work(&mut game, 0, Space::MeetingPlace, minor());
            work(&mut game, 1, Space::ReedBank, Detail::None);
        }
        let owner = &game.public.players[0];
        assert!(owner.played_cards.iter().any(|id| id == "A060"));
        assert!(!owner.improvements.contains(&Improvement::Fireplace2));
        assert!(game.public.improvement_market.contains(&Improvement::Fireplace2));
        assert!(!crate::engine::can_bake_bread(owner));
        assert!(crate::engine::can_bake_registered(&game.card_set, owner));
        let grain = owner.supply.grain;
        let food = owner.supply.food;
        assert!(grain > 0);
        let t = game
            .apply_with_decisions(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: CARD.into(),
                },
            })
            .unwrap();
        let Transition::Paused(decision) = t else {
            panic!("C107 must offer registered bake");
        };
        assert_eq!(decision.player, 0);
        assert!(
            matches!(&decision.kind, PendingKind::BakeBread { source_card, .. } if source_card == CARD)
        );
        for confirmed in [false, true] {
            let mut branch = game.clone();
            let done = branch
                .resolve_pending_and_resume(PendingResolution::BakeBread { confirmed })
                .unwrap();
            assert!(matches!(done, Transition::Completed));
            let owner = &branch.public.players[0];
            assert_eq!(owner.supply.grain, if confirmed { 0 } else { grain });
            assert_eq!(
                owner.supply.food,
                food + if confirmed { grain * 2 } else { 0 }
            );
            assert_eq!(
                Game::load_json(&branch.save_json().unwrap()).unwrap().public,
                branch.public
            );
        }
    }

    #[test]
    fn c107_real_feeding_bake_uses_owned_a060_after_returning_fireplace() {
        let set = card_set_for_game(2, true);
        let featured = [CARD, "A060"];
        let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut deck = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
            for (seat, hand) in hands.iter_mut().enumerate() {
                let reserved = if seat == 0 { 1 } else { 0 };
                hand.extend(deck.by_ref().take(7 - reserved).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 107,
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
        work(
            &mut game,
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: CARD.into(),
            },
        );
        work(&mut game, 1, Space::ReedBank, Detail::None);
        work(&mut game, 0, Space::ClayPit, Detail::None);
        work(&mut game, 1, Space::Forest, Detail::None);
        work(&mut game, 0, Space::ClayPit, Detail::None);
        work(&mut game, 1, Space::ReedBank, Detail::None);
        work(&mut game, 0, Space::Fishing, Detail::None);
        work(&mut game, 1, Space::Forest, Detail::None);
        let buy = || Detail::Buy {
            improvement: Improvement::Fireplace2,
            instant_bake: 0,
        };
        assert_eq!(game.public.round, 3);
        let fireplace_bought = game.legal_spaces().contains(&Space::MajorImprovement);
        if fireplace_bought {
            work(&mut game, 0, Space::MajorImprovement, buy());
        } else {
            work(&mut game, 0, Space::Fishing, Detail::None);
        }
        work(&mut game, 1, Space::ReedBank, Detail::None);
        work(&mut game, 0, Space::GrainSeeds, Detail::None);
        work(&mut game, 1, Space::Forest, Detail::None);
        assert_eq!(game.public.round, 4);
        if fireplace_bought {
            work(
                &mut game,
                0,
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "A060".into(),
                },
            );
        } else {
            work(&mut game, 0, Space::MajorImprovement, buy());
        }
        work(&mut game, 1, Space::ReedBank, Detail::None);
        if fireplace_bought {
            work(&mut game, 0, Space::GrainSeeds, Detail::None);
        } else {
            work(
                &mut game,
                0,
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "A060".into(),
                },
            );
        }
        assert_eq!(game.public.active_player, 1);
        assert!(game.will_harvest_after_work());
        let owner = &game.public.players[0];
        assert!(owner.played_cards.iter().any(|id| id == "A060"));
        assert!(!owner.improvements.contains(&Improvement::Fireplace2));
        assert!(game.public.improvement_market.contains(&Improvement::Fireplace2));
        assert!(!crate::engine::can_bake_bread(owner));
        assert!(crate::engine::can_bake_registered(&game.card_set, owner));
        let grain = owner.supply.grain;
        let food = owner.supply.food;
        assert!(grain > 0 && food >= 4);
        for accepted in [false, true] {
            let mut branch = game.clone();
            let mut feeding = vec![FeedingPlan::default(); 2];
            feeding[0].c107_bake_bread = accepted;
            let breeding: Vec<_> = branch.public.players.iter().map(BreedingPlan::simple).collect();
            let done = branch
                .apply_with_plans(
                    Action {
                        space: Space::Forest,
                        detail: Detail::None,
                    },
                    Some(feeding),
                    Some(breeding),
                    &crate::harvest::SimpleHarvestDetails,
                )
                .unwrap();
            assert!(matches!(done, Transition::Completed));
            assert_eq!(branch.public.round, 5);
            let owner = &branch.public.players[0];
            assert_eq!(owner.supply.grain, if accepted { 0 } else { grain });
            assert_eq!(
                owner.supply.food,
                food - 4 + if accepted { grain * 2 } else { 0 }
            );
            assert_eq!(owner.begging, 0);
            assert_eq!(
                Game::load_json(&branch.save_json().unwrap()).unwrap().public,
                branch.public
            );
        }
    }

    // ---------------- feeding-phase fixtures ----------------

    /// A 2-player game at round 4 (a harvest round) with C107 in `owner`'s
    /// played area, `grain`/`food` in that seat's stock, and optionally a
    /// fireplace (moved off the market, its single home).
    fn game_with_baker(owner: usize, grain: u32, food: u32, fireplace: bool) -> Game {
        let set = card_set_for_game(2, true);
        let config = Config {
            players: 2,
            seed: 107,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        let me = &mut game.public.players[owner];
        me.played_cards.push(CARD.to_owned());
        me.supply.set(Good::Grain, grain);
        me.supply.set(Good::Food, food);
        if fireplace {
            let market = &mut game.public.improvement_market;
            let pos = market
                .iter()
                .position(|imp| *imp == Improvement::Fireplace2)
                .expect("Fireplace2 starts in the improvement market");
            market.remove(pos);
            game.public.players[owner]
                .improvements
                .push(Improvement::Fireplace2);
        }
        game.public.round = 4;
        game
    }

    /// Runs one round-4 harvest with the given per-seat `c107_bake_bread`
    /// plan flags; every other plan field stays at its default.
    fn run_harvest(mut game: Game, bake_flags: [bool; 2]) -> Game {
        let mut feeding = vec![FeedingPlan::default(); 2];
        feeding[0].c107_bake_bread = bake_flags[0];
        feeding[1].c107_bake_bread = bake_flags[1];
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

    // ---------------- feeding-phase behaviour ----------------

    /// At the start of the feeding phase the accepted plan bakes every grain
    /// in stock once (fireplace: 2 grain -> 4 food), relative to the
    /// declined control run whose 6 stored food covers the 4-food meals.
    #[test]
    fn c107_feeding_bake_converts_all_grain_once_per_harvest() {
        let declined = run_harvest(game_with_baker(0, 2, 6, true), [false, false]);
        let baked = run_harvest(game_with_baker(0, 2, 6, true), [true, false]);
        assert_eq!(
            baked.public.players[0].supply.grain,
            declined.public.players[0].supply.grain - 2,
            "every grain in stock is baked by the one granted action"
        );
        assert_eq!(
            baked.public.players[0].supply.food,
            declined.public.players[0].supply.food + 4,
            "fireplace bake: 2 grain -> 4 food"
        );
    }

    /// The bake runs before the meal payment: with no stored food, the
    /// baked food exactly covers the family's 4-food meal, so the owner
    /// takes no begging markers. The control (bake declined) eats the
    /// 2 grain directly for 2 food value and still owes 2, so it takes
    /// 2 begging markers.
    #[test]
    fn c107_feeding_bake_food_covers_the_meal() {
        let declined = run_harvest(game_with_baker(0, 2, 0, true), [false, false]);
        let baked = run_harvest(game_with_baker(0, 2, 0, true), [true, false]);
        assert_eq!(declined.public.players[0].supply.grain, 0, "grain eaten raw");
        assert_eq!(declined.public.players[0].begging, 2, "still owes 2 food");
        assert_eq!(baked.public.players[0].supply.grain, 0);
        assert_eq!(baked.public.players[0].supply.food, 0, "4 baked - 4 eaten");
        assert_eq!(
            baked.public.players[0].begging, 0,
            "the baked food feeds the family: no begging markers"
        );
    }

    /// Contract C107-edge: declining the feeding-phase grant changes
    /// nothing (6 stored food covers the 4-food meals exactly).
    #[test]
    fn c107_feeding_declined_changes_nothing() {
        let declined = run_harvest(game_with_baker(0, 2, 6, true), [false, false]);
        assert_eq!(declined.public.players[0].supply.grain, 2);
        assert_eq!(declined.public.players[0].supply.food, 2);
        assert_eq!(declined.public.players[0].begging, 0);
    }

    /// Without a baking improvement the granted Bake Bread action cannot
    /// fire even when the plan accepts it.
    #[test]
    fn c107_feeding_without_a_baking_improvement_bakes_nothing() {
        let declined = run_harvest(game_with_baker(0, 2, 6, false), [false, false]);
        let accepted = run_harvest(game_with_baker(0, 2, 6, false), [true, false]);
        assert_eq!(
            accepted.public.players[0].supply.grain,
            declined.public.players[0].supply.grain
        );
        assert_eq!(accepted.public.players[0].supply.food, declined.public.players[0].supply.food);
    }

    /// The feeding grant is owner-only: seat 0's accepted plan does nothing
    /// without the card, and seat 1's card never bakes for seat 0.
    #[test]
    fn c107_feeding_bake_is_owner_only() {
        // C107 belongs to seat 1; only seat 1's plan flag may bake.
        let mut game = game_with_baker(1, 2, 6, true);
        game.public.players[0].supply.set(Good::Grain, 2);
        game.public.players[0].supply.set(Good::Food, 6);
        game.public.players[0]
            .improvements
            .push(Improvement::Fireplace3);
        let game = run_harvest(game, [true, false]);
        assert_eq!(game.public.players[0].supply.grain, 2, "seat 0 has no C107");
        assert_eq!(game.public.players[1].supply.grain, 2, "seat 1 declined");

        let mut game = game_with_baker(1, 2, 6, true);
        game.public.players[0].supply.set(Good::Grain, 2);
        game.public.players[0].supply.set(Good::Food, 6);
        game.public.players[0]
            .improvements
            .push(Improvement::Fireplace3);
        let game = run_harvest(game, [true, true]);
        assert_eq!(game.public.players[0].supply.grain, 2, "seat 0 still has no C107");
        assert_eq!(game.public.players[1].supply.grain, 0, "seat 1 baked");
    }

    /// C108 居候: the owner skips the whole harvest (field, feeding and
    /// breeding phases), so there is no feeding phase to bake at and the
    /// supplies stay untouched.
    #[test]
    fn c107_feeding_respects_the_c108_harvest_skip() {
        let mut game = game_with_baker(0, 2, 6, true);
        game.public.players[0].c108_next_harvest_skip.arm();
        let baked = run_harvest(game, [true, false]);
        assert_eq!(baked.public.players[0].supply.grain, 2);
        assert_eq!(baked.public.players[0].supply.food, 6);
    }
}
