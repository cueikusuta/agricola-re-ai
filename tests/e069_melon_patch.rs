//! E069 スイカ畑 (Melon Patch) - real game-path regression (Issue #2386).
//!
//! Every state change in these tests comes from a genuine game action: the
//! occupations are played at Lessons, the minor improvement at Meeting Place,
//! the vegetable is taken from the Vegetable Seeds space, the card field is
//! sown through the ordinary Grain Utilization Sow, and the harvest runs when
//! the round's last worker action ends it, using the feeding plan the owner
//! submits. No test injects a played card, a planted card field, or a
//! pre-built pending decision.
//!
//! Covered:
//! * the played card itself is one vegetable-only field (`vegetable_only`)
//!   that the real Sow accepts for vegetables;
//! * harvesting a non-last vegetable plows nothing;
//! * harvesting the LAST vegetable lets the owner plow exactly the chosen
//!   legal cell;
//! * declining the offer plows nothing;
//! * the printed 職業2 prerequisite is enforced transactionally at play.

use agricola_re_ai::card_field::{CardFieldCrop, CardFieldPlanting};
use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardKind, CardSet, PostPlayDestination,
};
use agricola_re_ai::engine::{card_field_sow_cell, Action, Detail, Plant};
use agricola_re_ai::harvest::{FeedingPlan, FeedSource, HarvestDetailPolicy};
use agricola_re_ai::model::{Crop, Observation, Space, Tile};
use agricola_re_ai::{Config, Game};

/// The owner's answer to the printed optional plow: accept every harvest once
/// the card is in play (the harvest hook must ignore the non-last vegetables)
/// or never accept.
///
/// The plan is built from the pre-harvest field phase (`Game::apply` plans from
/// a preview that already ran `harvest_fields`), so the decision cannot depend
/// on what is still standing on the card; it only names the cell. The hook
/// itself decides whether this harvest removed the LAST vegetable.
struct MelonPlow {
    accept: bool,
    cell: usize,
}

impl HarvestDetailPolicy for MelonPlow {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        // Keep the seeded vegetable for the card field: the feeding phase must
        // not eat it before the work phase sows it. Every source appears, so
        // the plan stays valid.
        let priorities = vec![
            FeedSource::StoredFood,
            FeedSource::Joinery,
            FeedSource::Pottery,
            FeedSource::Basketry,
            FeedSource::Cattle,
            FeedSource::Boar,
            FeedSource::Sheep,
            FeedSource::Grain,
            FeedSource::Vegetables,
        ];
        let owner = &obs.public.players[0];
        let card_in_play = obs.player_id == 0
            && owner.played_cards.iter().any(|id| id == "E069");
        FeedingPlan {
            priorities,
            e069_plow_field: (self.accept && card_in_play).then_some(self.cell),
            ..FeedingPlan::default()
        }
    }
}

fn scenario_card_set() -> CardSet {
    let actual = card_set_for_game(2, true)
        .definition("E069")
        .expect("E069 joins the distribution pool")
        .clone();
    let mut definitions = vec![actual];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for seat in 0..2 {
            for index in 0..7 {
                definitions.push(CardDefinition {
                    id: format!("E069_SCENARIO_{kind:?}_{seat}_{index}"),
                    kind,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: PostPlayDestination::PlayedArea,
                    use_limit: None,
                });
            }
        }
    }
    CardSet::new(definitions)
}

fn scenario_hands() -> Vec<Vec<String>> {
    (0..2)
        .map(|seat| {
            (0..7)
                .flat_map(|index| {
                    [
                        format!("E069_SCENARIO_Occupation_{seat}_{index}"),
                        // Seat 0 holds the real card in place of one of its
                        // seven printed minor improvements.
                        if seat == 0 && index == 0 {
                            "E069".to_owned()
                        } else {
                            format!("E069_SCENARIO_MinorImprovement_{seat}_{index}")
                        },
                    ]
                })
                .collect()
        })
        .collect()
}

fn scenario_game() -> Game {
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 69,
            additional_action_space_enabled: false,
        },
        scenario_card_set(),
        scenario_hands(),
        0,
    )
    .expect("the E069 scenario starts")
}

fn occupation_count(game: &Game, seat: usize) -> usize {
    game.public.players[seat]
        .played_cards
        .iter()
        .filter(|id| {
            game.card_set
                .definition(id)
                .is_some_and(|card| card.kind == CardKind::Occupation)
        })
        .count()
}

fn card_field_planting(game: &Game) -> Option<CardFieldPlanting> {
    game.public.players[0]
        .card_fields
        .iter()
        .find(|field| field.spec.card_id == "E069")
        .and_then(|field| field.slots.first().copied().flatten())
}

/// Filler placements that never touch the spaces this scenario needs.
fn filler(legal: &[Space]) -> Action {
    let space = [
        Space::DayLaborer,
        Space::Fishing,
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
    ]
    .into_iter()
    .find(|space| legal.contains(space))
    .expect("a filler space stays open");
    Action {
        space,
        detail: Detail::None,
    }
}

/// P0's next genuine action: two occupations at Lessons, E069 at Meeting Place,
/// one vegetable from Vegetable Seeds, then the ordinary Sow on the card field.
fn melon_action(
    game: &Game,
    legal: &[Space],
    occupation_to_play: &mut usize,
    sown: &mut bool,
) -> Action {
    let owner = &game.public.players[0];
    let planted = owner
        .played_cards
        .iter()
        .any(|id| id == "E069");
    if !planted && occupation_count(game, 0) < 2 && legal.contains(&Space::Lessons) {
        let card_id = format!("E069_SCENARIO_Occupation_0_{occupation_to_play}");
        *occupation_to_play += 1;
        return Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation { card_id },
        };
    }
    // The printed 職業2 prerequisite is checked at play, so the card is only
    // offered once both occupations are down.
    if !planted && occupation_count(game, 0) >= 2 && legal.contains(&Space::MeetingPlace) {
        return Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E069".to_owned(),
            },
        };
    }
    if !*sown && card_field_planting(game).is_none() {
        if owner.supply.vegetable == 0 && legal.contains(&Space::VegetableSeeds) {
            return Action {
                space: Space::VegetableSeeds,
                detail: Detail::None,
            };
        }
        if owner.supply.vegetable > 0 && legal.contains(&Space::GrainUtilization) {
            *sown = true;
            return Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![Plant {
                        cell: card_field_sow_cell(0, 0),
                        crop: Crop::Vegetable,
                        extra: false,
                    }],
                    bake: 0,
                },
            };
        }
    }
    filler(legal)
}

/// Play the real action loop (P1 only takes filler spaces) until `last_round`
/// has finished or, with `stop_after_sow_harvest`, until the first harvest
/// after the card field was sown has resolved (its stack shrank by one).
/// Returns the game and the round in which the card field was sown.
fn run(policy: &MelonPlow, last_round: u8, stop_after_sow_harvest: bool) -> (Game, Option<u8>) {
    // A card field receives the vegetable stack of 2 when it is sown.
    const SOWN_STACK: u8 = 2;
    let mut game = scenario_game();
    let mut occupations_played = 0usize;
    let mut sown = false;
    let mut sown_round = None;
    while !game.public.finished && game.public.round <= last_round {
        let round = game.public.round;
        if let Some(planting) = card_field_planting(&game) {
            sown_round.get_or_insert(round);
            if stop_after_sow_harvest && planting.remaining < SOWN_STACK {
                break;
            }
        }
        let legal = game.legal_spaces();
        let action = if game.public.active_player == 0 {
            melon_action(&game, &legal, &mut occupations_played, &mut sown)
        } else {
            filler(&legal)
        };
        game.apply_with_harvest_policy(action, policy)
            .expect("the real action resolves");
    }
    (game, sown_round)
}

/// The printed prerequisite is 職業2 and the cost is none.
#[test]
fn e069_requires_two_played_occupations_at_play() {
    let mut game = scenario_game();
    let before = game.state_hash();
    let error = game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E069".to_owned(),
            },
        })
        .expect_err("E069 needs two occupations");
    assert!(
        error.to_lowercase().contains("prerequisite"),
        "unexpected play error: {error}"
    );
    assert_eq!(
        game.state_hash(),
        before,
        "a rejected E069 play must not partially resolve"
    );

    // The same card is playable once the two occupations are played for real,
    // and playing it costs nothing else.
    let policy = MelonPlow {
        accept: false,
        cell: 10,
    };
    let (game, _) = run(&policy, 3, false);
    let owner = &game.public.players[0];
    assert!(owner.played_cards.iter().any(|id| id == "E069"));
    assert_eq!(occupation_count(&game, 0), 2);
    assert_eq!(
        owner.card_fields.len(),
        1,
        "the card registers exactly one card field"
    );
    assert_eq!(owner.card_fields[0].spec.card_id, "E069");
    assert_eq!(
        owner.card_fields[0].spec.allowed_crops,
        vec![CardFieldCrop::Vegetable],
        "スイカ畑 is a vegetable-only field"
    );
    assert_eq!(
        owner.card_fields[0].slots,
        vec![None],
        "one slot that plants vegetables"
    );
    assert_eq!(owner.card_fields[0].spec.plants_as_fields, 1);
    assert_eq!(
        owner.card_fields[0].spec.sow_harvest_like,
        agricola_re_ai::card_field::SowHarvestLike::LikeVegetable,
        "スイカ畑 sows and harvests like a vegetable"
    );
}

/// A non-last vegetable never plows, even though the owner accepted.
#[test]
fn e069_nonlast_vegetable_never_plows_in_the_real_harvest() {
    let policy = MelonPlow {
        accept: true,
        cell: 10,
    };
    let (game, sown_round) = run(&policy, 12, true);
    assert!(sown_round.is_some(), "the card field was sown by the real Sow");
    let owner = &game.public.players[0];
    let planting = card_field_planting(&game).expect("one vegetable stays on the card");
    assert_eq!(planting.crop, CardFieldCrop::Vegetable);
    assert_eq!(planting.remaining, 1, "the first harvest took one of two");
    assert_eq!(
        owner.farm_fields(),
        0,
        "harvesting a non-last vegetable must not plow"
    );
}

/// The last vegetable: the owner accepted, so exactly the chosen cell is
/// plowed, once.
#[test]
fn e069_last_vegetable_plows_the_chosen_cell_in_the_real_harvest() {
    let policy = MelonPlow {
        accept: true,
        cell: 10,
    };
    let (game, _) = run(&policy, 12, false);
    let owner = &game.public.players[0];
    assert!(
        card_field_planting(&game).is_none(),
        "the last vegetable was harvested"
    );
    assert_eq!(
        owner.farm_fields(),
        1,
        "the printed optional plow landed exactly once"
    );
    assert!(
        matches!(
            owner.farm[10].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        ),
        "the plow landed on the cell the owner named, and only there"
    );
    assert!(
        owner.supply.vegetable >= 1,
        "the harvested vegetables stayed in the owner's supply"
    );
}

/// Declining the printed option plows nothing while still harvesting.
#[test]
fn e069_declined_plow_leaves_the_farm_unchanged_in_the_real_harvest() {
    let policy = MelonPlow {
        accept: false,
        cell: 10,
    };
    let (game, _) = run(&policy, 12, false);
    let owner = &game.public.players[0];
    assert!(
        card_field_planting(&game).is_none(),
        "the card field was emptied by the harvest"
    );
    assert_eq!(owner.farm_fields(), 0, "declining plows nothing");
}
