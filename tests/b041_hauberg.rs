//! B041 ハウベルグ (Hauberg): the owner chooses which of wood 2 or wild boar 1
//! starts a four-round alternating schedule. Goods are collected at each
//! scheduled round start. The card is BGA-checked in the local card ledger;
//! this test does not claim official Lookout verification.

use agricola_re_ai::cards::{
    can_play, verified_band_b_cards, verified_basic_card_set, CardDefinition, CardEffect, CardKind,
    CardRequirement, CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Animal, Config, Game, Good, RoundSpacePayload, Space};
use agricola_re_ai::registry::build_default_registry;

fn b041() -> CardDefinition {
    verified_band_b_cards()
        .into_iter()
        .find(|card| card.id == "B041")
        .expect("B041 must be present in the B band")
}

fn set_and_hands() -> (CardSet, Vec<Vec<String>>) {
    let mut set = verified_basic_card_set(2).expect("base 2-player card set");
    set.definitions.push(b041());

    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation)
        .map(|card| card.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement)
        .map(|card| card.id.clone())
        .collect();
    let b041_index = minors.iter().position(|id| id == "B041").unwrap();
    let mut seat0_minors = vec!["B041".to_owned()];
    seat0_minors.extend(
        minors
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != b041_index)
            .take(6)
            .map(|(_, id)| id.clone()),
    );
    let mut seat0 = occupations[..7].to_vec();
    seat0.extend(seat0_minors);
    let mut seat1 = occupations[7..14].to_vec();
    seat1.extend(
        minors
            .iter()
            .filter(|id| !seat0.contains(id))
            .take(7)
            .cloned(),
    );
    (set, vec![seat0, seat1])
}

fn game(round: u8) -> Game {
    let (set, hands) = set_and_hands();
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 41041,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("B041 test game setup");
    while game.public.round < round {
        game.start_round().expect("advance to requested round");
    }
    game.public.players[0].supply.food = 20;
    // Keep the scheduled wild boar on the farm so the round-start gain can be
    // observed as an actual animal acquisition rather than overflow loss.
    game.public.players[0].farm[1].stable = true;

    // Put three occupations in play so the prerequisite can be exercised
    // through the same public state as a normal game.
    let occupations: Vec<String> = game.cards.hands[0]
        .iter()
        .filter(|id| {
            game.card_set
                .definition(id)
                .is_some_and(|card| card.kind == CardKind::Occupation)
        })
        .take(3)
        .cloned()
        .collect();
    for id in occupations {
        game.cards.hands[0].retain(|held| held != &id);
        let card = game.card_set.definition(&id).unwrap();
        game.public.players[0].card_points += card.points;
        game.public.players[0].played_cards.push(id);
    }
    game
}

fn schedule(game: &mut Game, first_payload: RoundSpacePayload) -> Result<(), String> {
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinorRoundSpaceOrder {
            card_id: "B041".to_owned(),
            first_payload,
        },
    })
    .map(|_| ())
}

#[test]
fn b041_is_registered_and_matches_printed_metadata() {
    let registry = build_default_registry().expect("default registry builds");
    assert!(
        registry.card_id("B041").is_some(),
        "B041 must be registered"
    );

    let card = b041();
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Food, 3)]);
    assert_eq!(card.points, 0);
    assert!(card.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::Prerequisite {
            rule: CardRequirement::MinimumOccupations(3)
        }
    )));
    assert!(card.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::OnPlayPlaceAlternatingPayloads {
            rounds: 4,
            first: RoundSpacePayload::Good {
                good: Good::Wood,
                amount: 2
            },
            second: RoundSpacePayload::Animal {
                animal: Animal::Boar,
                amount: 1
            },
        }
    )));
    assert!(
        !card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(_)
            }
        )),
        "B041 is eligible at every player count"
    );
    assert!(card
        .effects
        .contains(&CardEffect::StartRoundCollectOwnRoundSpace));
}

#[test]
fn b041_requires_three_occupations_and_three_food() {
    let mut set = verified_basic_card_set(2).expect("base card set");
    set.definitions.push(b041());
    let card = set.definition("B041").unwrap();
    let occupation_ids: Vec<String> = set
        .definitions
        .iter()
        .filter(|candidate| candidate.kind == CardKind::Occupation)
        .take(3)
        .map(|candidate| candidate.id.clone())
        .collect();
    let mut owner = agricola_re_ai::model::Player::new(0, 0);
    owner.supply.food = 3;
    owner.played_cards = occupation_ids[..2].to_vec();
    assert!(!can_play(&set, card, &owner, 5, 0));

    owner.played_cards.push(occupation_ids[2].clone());
    assert!(can_play(&set, card, &owner, 5, 0));
    owner.supply.food = 2;
    assert!(!can_play(&set, card, &owner, 5, 0));
}

#[test]
fn b041_owner_can_choose_either_order_and_collects_at_round_start() {
    let mut wood_first = game(5);
    schedule(
        &mut wood_first,
        RoundSpacePayload::Good {
            good: Good::Wood,
            amount: 2,
        },
    )
    .expect("wood-first play is legal");
    let deliveries = &wood_first.public.players[0].round_space_deliveries;
    assert_eq!(
        deliveries[&6][0].payload,
        RoundSpacePayload::Good {
            good: Good::Wood,
            amount: 2,
        }
    );
    assert_eq!(
        deliveries[&7][0].payload,
        RoundSpacePayload::Animal {
            animal: Animal::Boar,
            amount: 1,
        }
    );
    assert_eq!(
        deliveries[&8][0].payload,
        RoundSpacePayload::Good {
            good: Good::Wood,
            amount: 2,
        }
    );
    assert_eq!(
        deliveries[&9][0].payload,
        RoundSpacePayload::Animal {
            animal: Animal::Boar,
            amount: 1,
        }
    );
    let before_wood = wood_first.public.players[0].supply.wood;
    wood_first.start_round().expect("round 6 starts");
    assert_eq!(wood_first.public.round, 6);
    assert_eq!(wood_first.public.players[0].supply.wood, before_wood + 2);
    assert!(!wood_first.public.players[0]
        .round_space_deliveries
        .contains_key(&6));

    let mut boar_first = game(5);
    schedule(
        &mut boar_first,
        RoundSpacePayload::Animal {
            animal: Animal::Boar,
            amount: 1,
        },
    )
    .expect("boar-first play is legal");
    let deliveries = &boar_first.public.players[0].round_space_deliveries;
    assert_eq!(
        deliveries[&6][0].payload,
        RoundSpacePayload::Animal {
            animal: Animal::Boar,
            amount: 1,
        }
    );
    assert_eq!(
        deliveries[&7][0].payload,
        RoundSpacePayload::Good {
            good: Good::Wood,
            amount: 2,
        }
    );
    boar_first.start_round().expect("round 6 starts");
    assert_eq!(boar_first.public.players[0].animal_count(Animal::Boar), 1);
}

#[test]
fn b041_late_play_drops_unreachable_rounds_and_invalid_choice_is_atomic() {
    let mut late = game(13);
    let before = late.state_hash();
    assert!(schedule(
        &mut late,
        RoundSpacePayload::Good {
            good: Good::Stone,
            amount: 1,
        }
    )
    .is_err());
    assert_eq!(
        late.state_hash(),
        before,
        "invalid choice must not mutate state"
    );

    schedule(
        &mut late,
        RoundSpacePayload::Animal {
            animal: Animal::Boar,
            amount: 1,
        },
    )
    .expect("boar-first late play is legal");
    let deliveries = &late.public.players[0].round_space_deliveries;
    assert_eq!(deliveries.len(), 1);
    assert_eq!(deliveries[&14].len(), 1);
    assert_eq!(
        deliveries[&14][0].payload,
        RoundSpacePayload::Animal {
            animal: Animal::Boar,
            amount: 1,
        }
    );

    let mut final_round = game(14);
    schedule(
        &mut final_round,
        RoundSpacePayload::Good {
            good: Good::Wood,
            amount: 2,
        },
    )
    .expect("round 14 play is legal");
    assert!(final_round.public.players[0]
        .round_space_deliveries
        .is_empty());
}
