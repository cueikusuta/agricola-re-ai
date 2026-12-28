//! E070 輪作畑 (Crop Rotation Field) - real game-path regression (Issue #728).
//!
//! Every state change comes from a genuine action: the occupation is played at
//! Lessons, the minor improvement at Meeting Place, the grain is taken from
//! Grain Seeds, the card field is sown through the ordinary Grain Utilization
//! Sow, and harvesse run when the round's last worker action ends them with the
//! feeding plan the owner submits. No test injects a played card, a planted
//! card field, or a pre-built pending decision.
//!
//! Covered:
//! * the card is a standard grain/vegetable card field;
//! * a partial harvest (goods still on the card) never re-sows, even when the
//!   owner accepted the option;
//! * removing the LAST grain re-sows a vegetable stack of 2 for free;
//! * removing the LAST vegetable re-sows a grain stack of 3 for free;
//! * declining the option leaves the card field empty.

use agricola_re_ai::card_field::{CardFieldCrop, CardFieldPlanting, SowHarvestLike};
use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardKind, CardSet, PostPlayDestination,
};
use agricola_re_ai::engine::{card_field_sow_cell, Action, Detail, Plant};
use agricola_re_ai::harvest::{FeedingPlan, FeedSource, HarvestDetailPolicy};
use agricola_re_ai::model::{Crop, Observation, Space};
use agricola_re_ai::{Config, Game};

/// The owner's answer to the printed optional re-sow. `accept` answers yes on
/// every harvest that still holds a crop on the card, so a partial harvest is
/// also covered (the hook must ignore it).
struct RotationResow {
    accept: bool,
}

impl HarvestDetailPolicy for RotationResow {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        // Crops on the card field are safe here; keeping grain and vegetables
        // last stops the family from eating the seed for the next sow.
        let priorities = vec![
            FeedSource::StoredFood,
            FeedSource::Joinery,
            FeedSource::Pottery,
            FeedSource::Basketry,
            FeedSource::Sheep,
            FeedSource::Boar,
            FeedSource::Cattle,
            FeedSource::Vegetables,
            FeedSource::Grain,
        ];
        FeedingPlan {
            priorities,
            e070_resow: self.accept && obs.player_id == 0,
            ..FeedingPlan::default()
        }
    }
}

fn scenario_card_set() -> CardSet {
    let actual = card_set_for_game(2, true)
        .definition("E070")
        .expect("E070 joins the distribution pool")
        .clone();
    let mut definitions = vec![actual];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for seat in 0..2 {
            for index in 0..7 {
                definitions.push(CardDefinition {
                    id: format!("E070_SCENARIO_{kind:?}_{seat}_{index}"),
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
                        format!("E070_SCENARIO_Occupation_{seat}_{index}"),
                        if seat == 0 && index == 0 {
                            "E070".to_owned()
                        } else {
                            format!("E070_SCENARIO_MinorImprovement_{seat}_{index}")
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
            seed: 70,
            additional_action_space_enabled: false,
        },
        scenario_card_set(),
        scenario_hands(),
        0,
    )
    .expect("the E070 scenario starts")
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
        .find(|field| field.spec.card_id == "E070")
        .and_then(|field| field.slots.first().copied().flatten())
}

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

fn rotation_action(
    game: &Game,
    legal: &[Space],
    occupations_played: &mut usize,
    sown: &mut bool,
) -> Action {
    let owner = &game.public.players[0];
    let played = owner.played_cards.iter().any(|id| id == "E070");
    if !played && occupation_count(game, 0) < 1 && legal.contains(&Space::Lessons) {
        let card_id = format!("E070_SCENARIO_Occupation_0_{occupations_played}");
        *occupations_played += 1;
        return Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation { card_id },
        };
    }
    if !played && legal.contains(&Space::MeetingPlace) {
        return Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E070".to_owned(),
            },
        };
    }
    if !*sown && card_field_planting(game).is_none() {
        if owner.supply.grain == 0 && legal.contains(&Space::GrainSeeds) {
            return Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            };
        }
        if owner.supply.grain > 0 && legal.contains(&Space::GrainUtilization) {
            *sown = true;
            return Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![Plant {
                        cell: card_field_sow_cell(0, 0),
                        crop: Crop::Grain,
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
fn drive(
    mut game: Game,
    policy: &RotationResow,
    last_round: u8,
    stop_after_sow_harvest: bool,
    mut sown: bool,
) -> (Game, Option<u8>) {
    // A card field receives the grain stack of 3 when it is sown.
    const SOWN_STACK: u8 = 3;
    let mut occupations_played = 0usize;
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
            rotation_action(&game, &legal, &mut occupations_played, &mut sown)
        } else {
            filler(&legal)
        };
        game.apply_with_harvest_policy(action, policy)
            .expect("the real action resolves");
    }
    (game, sown_round)
}

fn run(policy: &RotationResow, last_round: u8, stop_after_sow_harvest: bool) -> (Game, Option<u8>) {
    drive(scenario_game(), policy, last_round, stop_after_sow_harvest, false)
}

/// The printed card is a standard field: it takes grain and vegetables with
/// the standard stack sizes, and the printed 職業1 prerequisite is enforced.
#[test]
fn e070_is_a_standard_grain_and_vegetable_card_field() {
    let mut game = scenario_game();
    let error = game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E070".to_owned(),
            },
        })
        .expect_err("E070 needs one played occupation");
    assert!(
        error.to_lowercase().contains("prerequisite"),
        "unexpected play error: {error}"
    );

    let policy = RotationResow { accept: false };
    let (game, sown_round) = run(&policy, 4, false);
    let owner = &game.public.players[0];
    assert!(owner.played_cards.iter().any(|id| id == "E070"));
    let field = &owner.card_fields[0];
    assert_eq!(field.spec.card_id, "E070");
    assert_eq!(
        field.spec.allowed_crops,
        vec![CardFieldCrop::Grain, CardFieldCrop::Vegetable]
    );
    assert_eq!(field.spec.sow_harvest_like, SowHarvestLike::StandardCrop);
    assert_eq!(field.spec.counts_as_fields, 1);
    assert_eq!(field.spec.plants_as_fields, 1);
    assert!(sown_round.is_some(), "the card field was sown by the real Sow");
    let planting = card_field_planting(&game).expect("the card field is planted");
    assert_eq!(planting.crop, CardFieldCrop::Grain);
    assert_eq!(
        planting.remaining, 2,
        "grain sown by the ordinary Sow places 3, and the round 4 harvest took one"
    );
}

/// A partial harvest never re-sows, even though the owner accepted.
#[test]
fn e070_partial_harvest_never_resows() {
    let policy = RotationResow { accept: true };
    let (game, sown_round) = run(&policy, 12, true);
    assert!(sown_round.is_some(), "the card field was sown by the real Sow");
    let planting = card_field_planting(&game).expect("grain stays on the card");
    assert_eq!(planting.crop, CardFieldCrop::Grain);
    assert_eq!(
        planting.remaining, 2,
        "a partial harvest leaves the remaining grain and re-sows nothing"
    );
    assert_eq!(
        game.public.players[0].farm_fields(),
        0,
        "輪作畑 never plows"
    );
}

/// Removing the last grain re-sows a vegetable stack, and removing the last
/// vegetable later re-sows a grain stack: both directions in one real game.
#[test]
fn e070_last_crop_removal_resows_the_opposite_crop() {
    let policy = RotationResow { accept: true };
    let (game, sown_round) = run(&policy, 9, false);
    assert!(sown_round.is_some(), "the card field was sown by the real Sow");
    // Grain sowed before round 4 is eaten down by the harvests of rounds 4, 7
    // and 9; the last removal at round 9 re-sows the opposite crop for free.
    let planting = card_field_planting(&game).expect("the last grain re-sowed a vegetable");
    assert_eq!(
        planting.crop,
        CardFieldCrop::Vegetable,
        "the opposite crop of grain is the vegetable"
    );
    assert_eq!(
        planting.remaining, 2,
        "a free vegetable re-sow places the vegetable stack of 2"
    );
    assert_eq!(
        game.public.players[0].supply.vegetable, 0,
        "the re-sow is free: it happens with no vegetable in the supply"
    );

    // The harvested vegetables are then eaten down, and the LAST vegetable
    // removal re-sows grain again in the same game.
    let (game, _) = drive(game, &policy, 14, false, true);
    let planting = card_field_planting(&game).expect("the last vegetable re-sowed grain");
    assert_eq!(planting.crop, CardFieldCrop::Grain);
    assert_eq!(
        planting.remaining, 2,
        "the round 14 harvest already took one of the three re-sowed grain"
    );
}

/// Declining leaves the card field empty after the last crop is removed.
#[test]
fn e070_declined_resow_leaves_the_card_field_empty() {
    let policy = RotationResow { accept: false };
    let (game, sown_round) = run(&policy, 12, false);
    assert!(sown_round.is_some());
    assert!(
        card_field_planting(&game).is_none(),
        "the card field stays empty when the owner declines"
    );
}
