//! Full-turn proof with a local-only C105 definition. Does not register the card.
use agricola_re_ai::cards::{card_set_for_game, CardDefinition, CardKind, PostPlayDestination};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::{BasketCarrierPurchase, FeedingPlan, HarvestDetailPolicy};
use agricola_re_ai::model::{Config, Game, Observation, Space};

fn before_final_worker() -> Game {
    let mut set = card_set_for_game(2, true);
    assert!(set.definition("C105").is_none());
    set.definitions.push(CardDefinition {
        id: "C105".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    });
    let mut hands = vec![vec!["C105".into()], Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != "C105");
        hands[0].extend(
            cards
                .by_ref()
                .take(if kind == CardKind::Occupation { 6 } else { 7 })
                .map(|c| c.id.clone()),
        );
        hands[1].extend(cards.take(7).map(|c| c.id.clone()));
    }
    let mut g = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 23,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for round in 1..=4 {
        g.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        g.apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .unwrap();
        if round == 1 {
            g.apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "C105".into(),
                },
            })
            .unwrap();
        } else {
            g.apply(Action {
                space: Space::ClayPit,
                detail: Detail::None,
            })
            .unwrap();
        }
        if round != 4 {
            g.apply(final_action()).unwrap();
        }
    }
    assert_eq!(g.public.round, 4);
    assert_eq!(g.public.active_player, 1);
    assert!(g.will_harvest_after_work());
    assert_eq!(g.public.players[0].supply.food, 10);
    g
}

fn final_action() -> Action {
    Action {
        space: Space::ReedBank,
        detail: Detail::None,
    }
}

struct PurchasePlan(Option<BasketCarrierPurchase>, usize);
impl HarvestDetailPolicy for PurchasePlan {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        FeedingPlan {
            c105_basket_purchase: if obs.player_id == self.1 {
                self.0
            } else {
                None
            },
            ..FeedingPlan::default()
        }
    }
}

#[test]
fn owner_round_four_purchase_and_decline_are_saved_and_replayed() {
    let before = before_final_worker();
    for choice in [
        None,
        Some(BasketCarrierPurchase::BeforeFeedingPayment),
        Some(BasketCarrierPurchase::AfterBreeding),
    ] {
        let mut g = before.clone();
        g.apply_with_harvest_policy(final_action(), &PurchasePlan(choice, 0))
            .unwrap();
        assert_eq!(g.public.round, 5);
        let s = &g.public.players[0].supply;
        let buy = u32::from(choice.is_some());
        assert_eq!(
            (s.food, s.wood, s.reed, s.grain),
            (6 - 2 * buy, buy, buy, buy)
        );
        let bytes = g.save_json().unwrap();
        assert_eq!(Game::load_json(&bytes).unwrap().save_json().unwrap(), bytes);
    }
    let mut unauthorized = before.clone();
    let bytes = unauthorized.save_json().unwrap();
    assert!(unauthorized
        .apply_with_harvest_policy(
            final_action(),
            &PurchasePlan(Some(BasketCarrierPurchase::AfterBreeding), 1)
        )
        .is_err());
    assert_eq!(unauthorized.save_json().unwrap(), bytes);
}
