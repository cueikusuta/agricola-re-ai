// E095 Miller (printed effects, paraphrased): on play the owner may pay
// normal cost for a baking improvement. Each other player's Grain Seeds
// action grants the owner Bake Bread. docs/rule-decisions.md C137 and
// engine/baking.rs identify Fireplace2, Fireplace3, Hearth4, Hearth5,
// ClayOven and StoneOven as the baking majors.
// As for A095/C072, buy_major_improvement uses PurchaseMode::Pay:
// Hearth4/Hearth5 support direct clay payment only, not Fireplace exchange.
// data/bga-card-specs/E095.json marks 2/3/4 unknown and has no printed
// MinimumPlayers or MaximumPlayers, so the wired registry deals at 2–4.
use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        id: "E095".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
        effects: vec![CardEffect::OtherPlayerInterruptCard {
            kind: OtherPlayerInterruptCardKind::E095Miller,
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{all_per_card_definitions, card_set_for_game};
    use crate::engine::{Action, Detail};
    use crate::harvest::SimpleHarvestDetails;
    use crate::model::{Config, Game, Improvement, Space};
    use crate::pending::{MajorOrMinorOption, PendingKind, PendingResolution, Transition};
    use Improvement::*;

    #[test]
    fn e095_real_other_seat_grain_seeds_offers_bake_with_only_a060() {
        use crate::model::Good;
        let set = card_set_for_game(2, true);
        let featured = ["E095", "A060"];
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
                seed: 95,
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
            improvement: Fireplace2,
            instant_bake: 0,
        };
        let minor = || Detail::PlayMinor {
            card_id: "A060".into(),
        };
        work(
            &mut game,
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E095".into(),
            },
        );
        work(&mut game, 1, Space::Forest, Detail::None);
        work(&mut game, 0, Space::ClayPit, Detail::None);
        work(&mut game, 1, Space::ReedBank, Detail::None);
        work(&mut game, 0, Space::ClayPit, Detail::None);
        work(&mut game, 1, Space::Forest, Detail::None);
        work(&mut game, 0, Space::GrainSeeds, Detail::None);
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
        } else {
            work(&mut game, 0, Space::MajorImprovement, buy());
        }
        work(&mut game, 1, Space::Forest, Detail::None);
        if fireplace_bought {
            work(&mut game, 0, Space::Fishing, Detail::None);
        } else {
            work(&mut game, 0, Space::MeetingPlace, minor());
        }
        work(&mut game, 1, Space::ReedBank, Detail::None);
        assert_eq!(game.public.round, 5);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "A060"));
        assert!(!game.public.players[0].improvements.contains(&Fireplace2));
        assert!(game.public.improvement_market.contains(&Fireplace2));
        assert!(!crate::engine::can_bake_bread(&game.public.players[0]));
        assert!(crate::engine::can_bake_registered(
            &game.card_set,
            &game.public.players[0]
        ));
        let grain = game.public.players[0].supply.get(Good::Grain);
        let food = game.public.players[0].supply.get(Good::Food);
        assert!(grain > 0);
        work(&mut game, 0, Space::Forest, Detail::None);
        let t = game
            .apply_with_decisions(Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            })
            .unwrap();
        let Transition::Paused(decision) = t else {
            panic!("E095 must offer non-actor registered bake");
        };
        assert_eq!(decision.player, 0);
        assert!(
            matches!(&decision.kind, PendingKind::BakeBread { source_card, trigger_space: Space::GrainSeeds } if source_card == "E095")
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
                food + if confirmed { 2 * grain } else { 0 }
            );
            assert_eq!(
                Game::load_json(&branch.save_json().unwrap()).unwrap().public,
                branch.public
            );
        }
    }

    #[test]
    fn e095_definition_and_collection() {
        let c = card_definition();
        assert_eq!(c.id, "E095");
        assert_eq!(c.kind, CardKind::Occupation);
        assert!(c.cost.is_empty());
        assert_eq!(c.points, 0);
        assert_eq!(c.use_limit, None);
        assert_eq!(c.post_play, PostPlayDestination::PlayedArea);
        assert!(all_per_card_definitions().iter().any(|d| d.id == c.id));
        for n in 2..=4 {
            assert!(card_set_for_game(n, true).definition("E095").is_some());
        }
    }

    fn game(clay: u32, stone: u32, grain: u32) -> Game {
        let mut set = crate::cards::verified_basic_card_set(2).unwrap();
        set.definitions.push(card_definition());
        set.definitions.push(
            card_set_for_game(2, true)
                .definition("E115")
                .unwrap()
                .clone(),
        );
        let mut hands = vec![vec!["E095".to_owned()], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut ids = set
                .definitions
                .iter()
                .filter(|c| c.kind == kind && c.id != "E095")
                .map(|c| c.id.clone());
            for (seat, hand) in hands.iter_mut().enumerate() {
                let count = if seat == 0 && kind == CardKind::Occupation {
                    6
                } else {
                    7
                };
                hand.extend(ids.by_ref().take(count));
            }
        }
        let mut g = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3273,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .unwrap();
        let s = &mut g.public.players[0].supply;
        s.clay = clay;
        s.stone = stone;
        s.grain = grain;
        g
    }

    fn action(space: Space) -> Action {
        Action {
            space,
            detail: if space == Space::Lessons {
                Detail::PlayOccupation {
                    card_id: "E095".into(),
                }
            } else {
                Detail::None
            },
        }
    }
    fn apply(g: &mut Game, space: Space) -> Transition {
        g.apply_with_plans(action(space), None, None, &SimpleHarvestDetails)
            .unwrap()
    }
    fn offer(g: &mut Game, expected: &[Improvement]) -> Vec<MajorOrMinorOption> {
        let Transition::Paused(d) = apply(g, Space::Lessons) else {
            panic!("missing build")
        };
        assert_eq!(d.player, 0);
        let PendingKind::MajorOrMinorImprovementAction {
            source_card,
            declinable: true,
            options,
            ..
        } = d.kind
        else {
            panic!("expected optional purchase")
        };
        assert_eq!(source_card, "E095");
        assert_eq!(options.len(), expected.len());
        for imp in expected {
            assert!(options.contains(&MajorOrMinorOption::Major {
                improvement_id: imp.id().into(),
                cost: imp.cost().into_iter().collect()
            }));
        }
        options
    }
    fn build(g: &mut Game, imp: Improvement, expected: &[Improvement]) {
        let options = offer(g, expected);
        let index=options.iter().position(|o|matches!(o,MajorOrMinorOption::Major{improvement_id,..} if improvement_id==imp.id())).unwrap();
        g.resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
            option: Some(index),
        })
        .unwrap();
        let p = &g.public.players[0];
        assert!(p.improvements.contains(&imp));
        assert_eq!((p.supply.clay, p.supply.stone), (0, 0));
    }
    #[test]
    fn e095_build_clay_oven_paying_normal_cost() {
        build(
            &mut game(3, 1, 0),
            ClayOven,
            &[Fireplace2, Fireplace3, ClayOven],
        );
    }
    #[test]
    fn e095_offers_fireplaces_hearths_and_stone_oven_at_normal_costs() {
        let mut g = game(5, 3, 0);
        g.public.players[0].supply.wood = 2;
        g.public.players[0].supply.reed = 2;
        let mut auto = g.clone();
        let before = g.public.players[0].supply.clone();
        offer(
            &mut g,
            &[
                Fireplace2, Fireplace3, Hearth4, Hearth5, ClayOven, StoneOven,
            ],
        );
        g.resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
            option: None,
        })
        .unwrap();
        auto.apply(action(Space::Lessons)).unwrap();
        for result in [&g, &auto] {
            assert_eq!(result.public.players[0].supply, before);
            assert!(result.public.players[0].improvements.is_empty());
            assert!(!result.has_pending());
        }
    }
    fn bake(g: &mut Game, confirmed: bool) {
        assert_eq!(g.public.active_player, 1);
        let grain = g.public.players[1].supply.grain;
        let workers = g.public.workers_placed[1];
        let Transition::Paused(d) = apply(g, Space::GrainSeeds) else {
            panic!("missing bake")
        };
        assert_eq!(d.player, 0);
        assert!(
            matches!(d.kind,PendingKind::BakeBread{source_card,trigger_space:Space::GrainSeeds} if source_card=="E095")
        );
        assert_eq!(
            d.context["card_index"],
            g.public.players[1].played_cards.len()
        );
        assert_eq!(
            g.resolve_pending_and_resume(PendingResolution::BakeBread { confirmed })
                .unwrap(),
            Transition::Completed
        );
        assert_eq!(g.public.players[1].supply.grain, grain + 1);
        assert_eq!(g.public.workers_placed[1], workers + 1);
        assert!(g.public.used_by_player[1].contains(&Space::GrainSeeds));
        assert_eq!(g.public.active_player, 0);
    }
    #[test]
    fn e095_other_player_grain_seeds_grants_bake_bread() {
        let mut g = game(2, 0, 1);
        build(&mut g, Fireplace2, &[Fireplace2]);
        let food = g.public.players[0].supply.food;
        let mut declined = g.clone();
        bake(&mut declined, false);
        assert_eq!(declined.public.players[0].supply.grain, 1);
        assert_eq!(declined.public.players[0].supply.food, food);
        let mut auto = g.clone();
        auto.apply(action(Space::GrainSeeds)).unwrap();
        bake(&mut g, true);
        for result in [&g, &auto] {
            let s = &result.public.players[0].supply;
            assert_eq!((s.grain, s.food), (0, food + 2));
        }
    }
    #[test]
    fn e095_after_seed_servant_finishes_once() {
        let mut g = game(2, 0, 1);
        build(&mut g, Fireplace2, &[Fireplace2]);
        g.public.players[1].played_cards.push("E115".into());
        g.public.improvement_market.retain(|&i| i != Fireplace3);
        g.public.players[1].improvements.push(Fireplace3);
        let mut auto = g.clone();
        let mut replay = g.clone();
        let food = g.public.players[0].supply.food;
        let Transition::Paused(first) = apply(&mut g, Space::GrainSeeds) else {
            panic!("missing Seed Servant")
        };
        assert_eq!(first.player, 1);
        assert!(
            matches!(first.kind, PendingKind::GrantedAction { source_card, .. } if source_card == "E115")
        );
        let Transition::Paused(second) = g
            .resolve_pending_and_resume(PendingResolution::GrantedAction { detail: None })
            .unwrap()
        else {
            panic!("missing Miller")
        };
        assert_eq!(second.player, 0);
        assert!(second.id > first.id);
        assert_eq!(second.context["card_index"], 1);
        assert!(
            matches!(second.kind, PendingKind::BakeBread { source_card, .. } if source_card == "E095")
        );
        assert_eq!(
            g.resolve_pending_and_resume(PendingResolution::BakeBread { confirmed: true })
                .unwrap(),
            Transition::Completed
        );
        auto.apply(action(Space::GrainSeeds)).unwrap();
        for i in replay.log.events.len()..auto.log.events.len() {
            replay
                .apply_recorded_at(&auto.log.events, i, false)
                .unwrap();
        }
        assert_eq!(replay.state_hash(), auto.state_hash());
        for result in [&g, &auto] {
            assert!(!result.has_pending());
            assert_eq!(result.public.players[1].supply.grain, 1);
            assert_eq!(result.public.workers_placed[1], 1);
            assert!(result.public.used_by_player[1].contains(&Space::GrainSeeds));
            assert_eq!(result.public.active_player, 0);
            assert_eq!(result.public.players[0].supply.food, food + 2);
            assert_eq!(result.public.card_uses["E095:WorkerPlaced"], 1);
        }
    }
    #[test]
    fn e095_own_grain_seeds_and_other_spaces_do_not_trigger() {
        let mut g = game(2, 0, 1);
        build(&mut g, Fireplace2, &[Fireplace2]);
        for space in [Space::Forest, Space::DayLaborer] {
            let mut branch = g.clone();
            assert!(matches!(apply(&mut branch, space), Transition::Completed));
            assert!(matches!(
                apply(&mut branch, Space::GrainSeeds),
                Transition::Completed
            ));
        }
        let mut empty = game(0, 0, 1);
        assert!(matches!(
            apply(&mut empty, Space::Lessons),
            Transition::Completed
        ));
        assert!(matches!(
            apply(&mut empty, Space::GrainSeeds),
            Transition::Completed
        ));
        g.public.players[0].supply.grain = 0;
        assert!(matches!(
            apply(&mut g, Space::GrainSeeds),
            Transition::Completed
        ));
    }
    #[test]
    fn e095_both_stone_oven_build_and_two_other_player_grain_seeds() {
        // Earn the inventory through logged moves so load_json can replay
        // the whole game from its initial deal, including the harvests.
        let mut g = game(0, 0, 0);
        let mut replay = g.clone();
        for round in 1..=9 {
            let first = match round {
                1 => Space::ClayPit,
                2..=5 => Space::GrainSeeds,
                _ if g.public.accumulations.get(&Space::WesternQuarry) == Some(&3) => {
                    Space::WesternQuarry
                }
                _ => Space::Forest,
            };
            for space in [first, Space::ReedBank, Space::DayLaborer, Space::Fishing] {
                g.apply(action(space)).unwrap();
            }
        }
        let stock = &g.public.players[0].supply;
        assert_eq!((stock.clay, stock.stone, stock.grain), (1, 3, 4));
        let food = g.public.players[0].supply.food;
        let mut paused = g.clone();
        offer(&mut paused, &[StoneOven]);
        let save = paused.save_json().unwrap();
        let loaded = Game::load_json(&save).unwrap();
        assert!(loaded.has_pending());
        assert_eq!(loaded.save_json().unwrap(), save);
        build(&mut g, StoneOven, &[StoneOven]);
        bake(&mut g, true);
        assert_eq!(g.public.players[0].supply.grain, 2);
        g.apply(action(Space::Forest)).unwrap();
        g.apply(action(Space::DayLaborer)).unwrap();
        assert_eq!(g.public.round, 11);
        g.apply(action(Space::Forest)).unwrap();
        bake(&mut g, true);
        let s = &g.public.players[0].supply;
        assert_eq!((s.grain, s.food), (0, food + 16));
        let save = g.save_json().unwrap();
        assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
        // Replay from the initial deal, preserving interactive pauses.
        for i in replay.log.events.len()..g.log.events.len() {
            replay.apply_recorded_at(&g.log.events, i, false).unwrap();
        }
        assert_eq!(replay.state_hash(), g.state_hash());
    }
}
