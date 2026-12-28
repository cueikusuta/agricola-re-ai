//! B048 森の石 (Forest Stone): printed 1 point, prerequisite 1 occupation, OR
//! play cost 2 wood / 1 stone (`CardEffect::PlayCost`, spec `play.cost_expr`),
//! and the card-local food counter (2 food on play; each wood accumulation
//! space moves 1 food off the card; each stone accumulation space adds 2).
//!
//! Spec: `data/bga-card-specs/B048.json`.
//! Contract: `data/bga-card-tests/B048.json`.

#[path = "card_scenarios/harness.rs"]
mod harness;

use agricola_re_ai::cards::{
    card_set_for_game, CardEffect, CardKind, CardRequirement, PlayCostAtom, PlayCostExpr,
    PostPlayDestination,
};
use agricola_re_ai::engine::Detail;
use agricola_re_ai::model::{Good, RoundCard, Space};
use harness::Scenario;

const CARD: &str = "B048";
const SPEC: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/data/bga-card-specs/B048.json"
));

fn card_food(s: &Scenario) -> u32 {
    s.game
        .public
        .card_accumulations
        .get(&0)
        .and_then(|cards| cards.get(CARD))
        .and_then(|goods| goods.get(&Good::Food))
        .copied()
        .unwrap_or(0)
}

fn seed_card_food(s: &mut Scenario, amount: u32) {
    s.game
        .public
        .card_accumulations
        .entry(0)
        .or_default()
        .entry(CARD.to_string())
        .or_default()
        .insert(Good::Food, amount);
}

/// Advance the round schedule so exactly `cards` are face up, keeping all 14
/// scheduled cards accounted for and staying inside stage order.
fn set_revealed(s: &mut Scenario, cards: &[RoundCard]) {
    let mut deck: Vec<RoundCard> = s.game.hidden_round_deck.clone();
    deck.append(&mut s.game.public.revealed);
    s.game.public.revealed.clear();
    for card in cards {
        deck.retain(|c| c != card);
        s.game.public.revealed.push(*card);
    }
    s.game.hidden_round_deck = deck;
    s.game.public.round = s.game.public.revealed.len() as u8;
}

/// Play harmless collection spaces until `seat` is active and `target` is legal.
fn until(s: &mut Scenario, seat: usize, target: Space) {
    for _ in 0..120 {
        if s.game.public.active_player == seat && s.game.legal_spaces().contains(&target) {
            return;
        }
        let legal = s.game.legal_spaces();
        let pick = [
            Space::Forest,
            Space::ClayPit,
            Space::Copse,
            Space::Grove,
            Space::ReedBank,
            Space::Hollow,
            Space::Fishing,
            Space::DayLaborer,
            Space::GrainSeeds,
            Space::VegetableSeeds,
            Space::TravelingPlayers,
            Space::WesternQuarry,
            Space::EasternQuarry,
        ]
        .into_iter()
        .find(|space| *space != target && legal.contains(space))
        .expect("a harmless collection space");
        s.must_apply(pick, Detail::None);
    }
    panic!("could not reach {target:?} for seat {seat}");
}

fn playable_setup(players: usize) -> Scenario {
    let mut s = Scenario::new(players);
    s.set_round(1)
        .add_played_occupations(0, 1, &[])
        .give_hand_card(0, CARD);
    s
}

#[test]
fn b048_definition_matches_printed_card_and_spec() {
    let set = card_set_for_game(2, true);
    let definition = set.definition(CARD).expect("B048 registered");

    assert_eq!(definition.kind, CardKind::MinorImprovement);
    assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(definition.use_limit, None);
    assert!(
        definition.cost.is_empty(),
        "the OR cost leaves no separate base cost"
    );
    assert_eq!(definition.points, 1);
    assert_eq!(
        definition.effects,
        vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(1),
            },
            CardEffect::PlayCost {
                expr: PlayCostExpr::OneOf {
                    options: vec![
                        PlayCostExpr::Item {
                            item: PlayCostAtom::Good {
                                good: Good::Wood,
                                amount: 2,
                            },
                        },
                        PlayCostExpr::Item {
                            item: PlayCostAtom::Good {
                                good: Good::Stone,
                                amount: 1,
                            },
                        },
                    ],
                },
            },
            CardEffect::OnPlayPlaceOnCard {
                good: Good::Food,
                amount: 2,
            },
            CardEffect::AfterWorkerGainFromCard {
                space: Space::Forest,
                good: Good::Food,
                amount: 1,
            },
            CardEffect::AfterWorkerGainFromCard {
                space: Space::Copse,
                good: Good::Food,
                amount: 1,
            },
            CardEffect::AfterWorkerGainFromCard {
                space: Space::Grove,
                good: Good::Food,
                amount: 1,
            },
            CardEffect::AfterWorkerPlaceOnCard {
                space: Space::WesternQuarry,
                good: Good::Food,
                amount: 2,
            },
            CardEffect::AfterWorkerPlaceOnCard {
                space: Space::EasternQuarry,
                good: Good::Food,
                amount: 2,
            },
        ]
    );

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B048 spec JSON");
    assert_eq!(spec["card_id"], CARD);
    assert_eq!(spec["identity"]["name_ja"], "森の石");
    assert_eq!(spec["identity"]["name_en"], "Forest Stone");
    assert_eq!(spec["play"]["printed_points"], 1);
    assert!(spec["play"]["cost"].is_null());
    assert!(spec["play"]["alternative_cost_notes"].is_null());
    assert_eq!(spec["play"]["cost_expr"]["type"], "one_of");
    let options = spec["play"]["cost_expr"]["options"]
        .as_array()
        .expect("cost options");
    assert_eq!(options.len(), 2);
    assert_eq!(options[0]["item"]["good"], "wood");
    assert_eq!(options[0]["item"]["amount"], 2);
    assert_eq!(options[1]["item"]["good"], "stone");
    assert_eq!(options[1]["item"]["amount"], 1);
    assert_eq!(
        spec["play"]["prerequisites"][0]["predicate"],
        "occupation_count"
    );
    assert_eq!(spec["play"]["prerequisites"][0]["params"]["n"], 1);
    assert_eq!(spec["post_play"]["destination"], "played_area");
    assert_eq!(spec["review"]["status"], "bga_checked");
    assert_eq!(spec["review"]["implementation_status"], "tested");
    assert!(spec["review"]["unresolved_fields"]
        .as_array()
        .expect("unresolved fields")
        .is_empty());
}

#[test]
fn b048_play_pays_two_wood_and_places_two_food_on_card() {
    let mut s = playable_setup(2);
    s.set_good(0, Good::Wood, 2)
        .set_good(0, Good::Stone, 1)
        .set_good(0, Good::Food, 0);
    let points_before = s.player(0).card_points;

    s.must_apply(
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: CARD.into(),
        },
    );

    assert_eq!(s.good(0, Good::Wood), 0, "the first printed option pays 2 wood");
    assert_eq!(s.good(0, Good::Stone), 1, "stone is untouched");
    assert_eq!(s.good(0, Good::Food), 0, "card food comes from the supply");
    assert_eq!(card_food(&s), 2);
    assert!(s.player(0).played_cards.iter().any(|id| id == CARD));
    assert_eq!(s.player(0).card_points, points_before + 1);
}

#[test]
fn b048_play_pays_one_stone_when_wood_is_short() {
    let mut s = playable_setup(2);
    s.set_good(0, Good::Wood, 0)
        .set_good(0, Good::Stone, 1)
        .set_good(0, Good::Food, 0);

    s.must_apply(
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: CARD.into(),
        },
    );

    assert_eq!(s.good(0, Good::Stone), 0, "the second printed option pays 1 stone");
    assert_eq!(s.good(0, Good::Wood), 0);
    assert_eq!(card_food(&s), 2);
    assert!(s.player(0).played_cards.iter().any(|id| id == CARD));
}

#[test]
fn b048_cost_option_selects_the_stone_branch_explicitly() {
    let mut s = playable_setup(2);
    s.set_good(0, Good::Wood, 2)
        .set_good(0, Good::Stone, 1)
        .set_good(0, Good::Food, 0);

    s.must_apply(
        Space::MeetingPlace,
        Detail::PlayMinorCostOption {
            card_id: CARD.into(),
            cost_option: 1,
        },
    );

    assert_eq!(s.good(0, Good::Wood), 2, "wood is untouched");
    assert_eq!(s.good(0, Good::Stone), 0, "cost option 1 pays 1 stone");
    assert_eq!(card_food(&s), 2);

    // Option 0 picks the wood branch even when a stone is also available.
    let mut wood = playable_setup(2);
    wood.set_good(0, Good::Wood, 2)
        .set_good(0, Good::Stone, 1)
        .set_good(0, Good::Food, 0);
    wood.must_apply(
        Space::MeetingPlace,
        Detail::PlayMinorCostOption {
            card_id: CARD.into(),
            cost_option: 0,
        },
    );
    assert_eq!(wood.good(0, Good::Wood), 0);
    assert_eq!(wood.good(0, Good::Stone), 1);
}

#[test]
fn b048_unpayable_or_cost_rejects_the_play_without_state_change() {
    let mut s = playable_setup(2);
    s.set_good(0, Good::Wood, 1)
        .set_good(0, Good::Stone, 0)
        .set_good(0, Good::Food, 0);
    let before = s.game.save_json().unwrap();

    assert!(
        s.apply(
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: CARD.into(),
            },
        )
        .is_err(),
        "1 wood and 0 stone pays neither branch"
    );
    assert_eq!(s.game.save_json().unwrap(), before);
}

#[test]
fn b048_requires_one_played_occupation() {
    let mut s = Scenario::new(2);
    s.set_round(1)
        .give_hand_card(0, CARD)
        .set_good(0, Good::Wood, 2)
        .set_good(0, Good::Stone, 1);
    let before = s.game.save_json().unwrap();

    assert!(
        s.apply(
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: CARD.into(),
            },
        )
        .is_err(),
        "no played occupation means the prerequisite is unmet"
    );
    assert_eq!(s.game.save_json().unwrap(), before);

    s.add_played_occupations(0, 1, &[]);
    s.must_apply(
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: CARD.into(),
        },
    );
    assert!(s.player(0).played_cards.iter().any(|id| id == CARD));
    assert_eq!(card_food(&s), 2);
}

#[test]
fn b048_wood_accumulation_spaces_move_one_food_from_card_to_supply() {
    let mut s = Scenario::new(4);
    s.set_round(1).place_played_card(0, CARD);
    seed_card_food(&mut s, 2);

    until(&mut s, 0, Space::Forest);
    let food_before = s.good(0, Good::Food);
    s.must_apply(Space::Forest, Detail::None);
    assert_eq!(card_food(&s), 1);
    assert_eq!(s.good(0, Good::Food), food_before + 1);

    // Another player's use of a wood space never touches the owner's card.
    until(&mut s, 1, Space::Copse);
    let owner_food = s.good(0, Good::Food);
    s.must_apply(Space::Copse, Detail::None);
    assert_eq!(card_food(&s), 1);
    assert_eq!(s.good(0, Good::Food), owner_food);

    until(&mut s, 0, Space::Grove);
    s.must_apply(Space::Grove, Detail::None);
    assert_eq!(card_food(&s), 0);
    assert_eq!(s.good(0, Good::Food), owner_food + 1);

    // Empty card: the next wood space moves nothing and never goes negative.
    until(&mut s, 0, Space::Forest);
    let owner_food = s.good(0, Good::Food);
    s.must_apply(Space::Forest, Detail::None);
    assert_eq!(card_food(&s), 0);
    assert_eq!(s.good(0, Good::Food), owner_food);
}

#[test]
fn b048_stone_accumulation_spaces_add_two_food_to_card() {
    for (space, seed, expected) in [
        (Space::WesternQuarry, 0, 2),
        (Space::EasternQuarry, 1, 3),
    ] {
        let mut s = Scenario::new(4);
        set_revealed(
            &mut s,
            &[RoundCard::WesternQuarry, RoundCard::EasternQuarry],
        );
        s.place_played_card(0, CARD);
        seed_card_food(&mut s, seed);

        until(&mut s, 0, space);
        s.must_apply(space, Detail::None);
        assert_eq!(
            card_food(&s),
            expected,
            "{space:?} adds 2 food onto the card"
        );
    }
}
