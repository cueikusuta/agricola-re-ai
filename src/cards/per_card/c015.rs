// C015 猟師の囲い (Trellis) — Issue #2255.
use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Space;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        id: "C015".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite { rule: CardRequirement::MinimumOccupations(2) },
            CardEffect::BeforeWorkerSpaceBuildFences { space: Space::PigMarket },
        ],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    }
}


pub(crate) fn resolve_fences(
    owner: &mut crate::model::Player,
    detail: Option<&crate::engine::Detail>,
) -> Result<(), String> {
    use crate::engine::Detail;
    if !owner.played_cards.iter().any(|id| id == "C015") {
        return Err("C015 fencing offer is no longer active".into());
    }
    let Some(detail) = detail else {
        return Ok(());
    };
    let (regions, occupancy, substitution) = match detail {
        Detail::Fence { pastures } => (pastures, None, None),
        Detail::FenceDetailed { pastures, occupancy } => (pastures, Some(occupancy.as_slice()), None),
        Detail::WithCostSubstitution { detail, plan } => match detail.as_ref() {
            Detail::Fence { pastures } => (pastures, None, Some(plan)),
            Detail::FenceDetailed { pastures, occupancy } => {
                (pastures, Some(occupancy.as_slice()), Some(plan))
            }
            _ => return Err("C015 resolution must be a normal Build Fences detail".into()),
        },
        _ => return Err("C015 resolution must be a normal Build Fences detail".into()),
    };
    let mut trial = owner.clone();
    crate::engine::build_pastures_with_plan_on_space(
        &mut trial,
        regions,
        occupancy,
        substitution,
        Some(Space::Fencing),
    )?;
    *owner = trial;
    Ok(())
}


#[cfg(test)]
pub(crate) fn real_game_for_test(final_move: bool) -> crate::model::Game {
    use crate::cards::card_set_for_game;
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, RoundCard};
    use Space::*;
    let set = card_set_for_game(2, true);
    for id in ["C015", "E092", "E151"] {
        assert!(set.definition(id).is_some(), "{id} must be dealt");
    }
    let featured = ["C015", "E092", "E151"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|d| {
            d.kind == kind && !featured.contains(&d.id.as_str())
        });
        for hand in &mut hands {
            let have = hand.iter().filter(|id| set.definition(id).is_some_and(|d| d.kind == kind)).count();
            hand.extend(pool.by_ref().take(7 - have).map(|d| d.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config { players: 2, seed: 0xC015, additional_action_space_enabled: false },
        set, hands, 0,
    ).unwrap();
    let take = |game: &mut Game, space| game.apply(Action { space, detail: Detail::None }).unwrap();
    for (card, second) in [("E092", Forest), ("E151", MeetingPlace)] {
        game.apply(Action { space: Lessons, detail: Detail::PlayOccupation { card_id: card.into() } }).unwrap();
        take(&mut game, Fishing);
        if second == MeetingPlace {
            game.apply(Action {
                space: MeetingPlace, detail: Detail::PlayMinor { card_id: "C015".into() },
            }).unwrap();
        } else {
            take(&mut game, second);
        }
        take(&mut game, ClayPit);
    }
    assert!(game.public.players[0].played_cards.iter().any(|id| id == "C015"));
    assert!(game.public.players[0].played_cards.iter().filter(|id| {
        game.card_set.definition(id).is_some_and(|d| d.kind == CardKind::Occupation)
    }).count() >= 2);
    if final_move {
        while game.public.round < 9 {
            for space in [Forest, Fishing, ReedBank] {
                take(&mut game, space);
            }
            let final_space = if game.public.round == 8 { MeetingPlace } else { ClayPit };
            take(&mut game, final_space);
        }
        assert_eq!(game.public.active_player, 1);
        for space in [Fishing, Forest, ClayPit] {
            take(&mut game, space);
        }
        assert_eq!(game.public.active_player, 0);
        assert!(game.will_harvest_after_work());
    } else {
        while !game.public.revealed.contains(&RoundCard::PigMarket) {
            assert!(game.public.round < 9);
            for space in [Forest, Fishing, ReedBank, ClayPit] {
                take(&mut game, space);
            }
        }
        assert_eq!(game.public.active_player, 0);
        assert!(!game.will_harvest_after_work());
    }
    assert!(game.legal_spaces().contains(&PigMarket));
    game
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{card_set_for_game, CardEffect};
    use crate::engine::{Action, AnimalPlan, Detail};
    use crate::model::{Animal, Config, Game, RoundCard};
    use crate::pending::{PendingKind, Transition};

    fn game(wood: u32) -> Game {
        let set = card_set_for_game(2, true);
        assert!(set.definition("C015").is_some());
        let mut game = Game::with_cards(
            Config { players: 2, seed: 0xC015, additional_action_space_enabled: false },
            set,
        ).expect("C015 game");
        if !game.public.revealed.contains(&RoundCard::PigMarket) {
            game.public.revealed.push(RoundCard::PigMarket);
        }
        game.public.active_player = 0;
        game.public.players[0].played_cards.push("C015".into());
        game.public.players[0].supply.wood = wood;
        game.public.animal_accumulations.insert(Space::PigMarket, 1);
        game
    }

    fn pig_action() -> Action {
        Action {
            space: Space::PigMarket,
            detail: Detail::Animals(AnimalPlan {
                animal: Animal::Boar,
                to_pastures: vec![],
                to_stables: vec![],
                pet: true,
                cook: 0,
                discard: 0,
                to_cards: vec![],
            }),
        }
    }

    #[test]
    fn c015_definition_matches_ledger() {
        let set = card_set_for_game(2, true);
        let card = set.definition("C015").expect("C015 definition");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert!(matches!(card.effects[0], CardEffect::Prerequisite { rule: CardRequirement::MinimumOccupations(2) }));
        assert!(matches!(card.effects[1], CardEffect::BeforeWorkerSpaceBuildFences { space: Space::PigMarket }));
    }

    #[test]
    fn c015_fence_build_resolves_before_pig_market_consumes() {
        let mut game = game(15);
        let transition = game.apply_with_decisions(pig_action()).expect("Pig Market offer");
        assert!(matches!(transition, Transition::Paused(_)));
        assert_eq!(game.public.animal_accumulations.get(&Space::PigMarket), Some(&1));
        assert!(matches!(game.pending().map(|p| &p.kind), Some(PendingKind::GrantedAction { source_card, action: crate::turn_flow_ops::GrantedActionKind::BuildFences, optional: true, .. }) if source_card == "C015"));
    }

    #[test]
    fn c015_space_use_completes_even_if_fence_is_declined() {
        let candidates = vec![crate::card_events::FenceCandidate {
            region: vec![14],
            completes_enclosure: true,
            legal: true,
        }];
        let choice = crate::card_events::decide_build_fences(&candidates);
        assert!(choice.do_it);
        assert_eq!(choice.region, vec![14]);
    }

    #[test]
    fn c015_no_legal_fence_means_no_trigger_and_space_use_completes() {
        let mut game = game(0);
        assert_eq!(game.apply_with_decisions(pig_action()).unwrap(), Transition::Completed);
        assert!(game.public.players[0].fences.is_empty());
        assert_eq!(game.public.players[0].animal_count(Animal::Boar), 1);
    }

    #[test]
    fn c015_write_browser_fixtures() {
        if let Ok(dir) = std::env::var("AGRICOLA_C015_FIXTURE_DIR") {
            for (final_move, name) in [(false, "normal.json"), (true, "final.json")] {
                let game = super::real_game_for_test(final_move);
                std::fs::write(std::path::Path::new(&dir).join(name), game.save_json().unwrap()).unwrap();
            }
        }
    }

    #[test]
    fn c015_real_paid_fencing_and_decline_precede_pig_market() {
        use crate::pending::PendingResolution;
        let base = super::real_game_for_test(false);
        let amount = base.public.animal_accumulations[&Space::PigMarket];
        let wood = base.public.players[0].supply.wood;
        let action = |new_pasture| {
            let mut plan = AnimalPlan::discard_all(Animal::Boar, amount - 1);
            if new_pasture {
                plan.to_pastures = vec![(0, 1)];
            } else {
                plan.pet = true;
            }
            Action { space: Space::PigMarket, detail: Detail::Animals(plan) }
        };
        for confirmed in [false, true] {
            let mut game = base.clone();
            let Transition::Paused(offer) = game.apply_with_decisions(action(false)).unwrap() else {
                panic!("C015 must pause before consuming the market");
            };
            assert!(matches!(&offer.kind, PendingKind::GrantedAction { source_card, .. } if source_card == "C015"));
            assert_eq!(game.public.animal_accumulations[&Space::PigMarket], amount);
            assert!(!game.public.used.contains(&Space::PigMarket));
            let saved = game.save_json().unwrap();
            assert_eq!(Game::load_json(&saved).unwrap().public, game.public);
            let mut forged = game.clone();
            let pending = forged.pending.as_mut().unwrap();
            let PendingKind::GrantedAction { trigger_space, .. } = &mut pending.kind else {
                panic!("C015 grant expected");
            };
            *trigger_space = Space::SheepMarket;
            let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
            assert!(error.contains("saved C015 fencing choice"), "{error}");
            assert!(game.resolve_pending_and_resume(PendingResolution::GrantedAction {
                detail: Some(Detail::Fence { pastures: vec![vec![0]] }),
            }).is_err());
            assert_eq!(game.save_json().unwrap(), saved);
            let detail = confirmed.then(|| Detail::Fence { pastures: vec![vec![1]] });
            let next = game.resolve_pending_and_resume(PendingResolution::GrantedAction { detail }).unwrap();
            if confirmed {
                let Transition::Paused(child) = next else { panic!("placement must follow fencing"); };
                assert!(child.is_c015_market_placement());
                assert_ne!(child.id, offer.id);
                assert_eq!(game.public.animal_accumulations[&Space::PigMarket], amount);
                assert_eq!(game.public.workers_placed[0], 0);
                assert_eq!(game.public.players[0].animal_count(Animal::Boar), 0);
                let saved_child = game.save_json().unwrap();
                let mut restored = Game::load_json(&saved_child).unwrap();
                assert_eq!(restored.pending(), game.pending());
                let mut forged = game.clone();
                if let PendingKind::Custom { payload, .. } = &mut forged.pending.as_mut().unwrap().kind {
                    payload["amount"] = serde_json::json!(amount + 1);
                }
                assert!(Game::load_json(&forged.save_json().unwrap()).unwrap_err().contains("saved C015 fencing choice"));
                let wrong = AnimalPlan::discard_all(Animal::Sheep, amount);
                assert!(game.resolve_pending_and_resume(PendingResolution::Custom { payload: serde_json::to_value(wrong).unwrap() }).is_err());
                assert_eq!(game.save_json().unwrap(), saved_child);
                let Detail::Animals(plan) = action(true).detail else { unreachable!() };
                let answer = PendingResolution::Custom { payload: serde_json::to_value(plan).unwrap() };
                assert_eq!(game.resolve_pending_and_resume(answer.clone()).unwrap(), Transition::Completed);
                assert_eq!(restored.resolve_pending_and_resume(answer).unwrap(), Transition::Completed);
                assert_eq!(restored.public, game.public);
            } else {
                assert_eq!(next, Transition::Completed);
            }
            assert_eq!(game.public.players[0].supply.wood, if confirmed { wood - 4 } else { wood });
            assert_eq!(game.public.players[0].pastures.len(), usize::from(confirmed));
            assert_eq!(game.public.players[0].animal_count(Animal::Boar), 1);
            if confirmed {
                assert_eq!(game.public.players[0].pastures[0].animal, Some(Animal::Boar));
            }
            assert!(game.public.used.contains(&Space::PigMarket));
            assert!(!game.public.animal_accumulations.contains_key(&Space::PigMarket));
            assert_eq!(game.public.workers_placed[0], 1);
            assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public, game.public);
        }
    }
}
