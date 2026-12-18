//! This explicitly named fixture is compiled only for Rust tests. It
//! does not provide a way to seed, register, or distribute E070 in a game.
use super::{Choice, GrainField};
use crate::card_field::{register_card_field, CardFieldCrop, CardFieldPlanting, CardFieldSpec};
use crate::cards::{card_set_for_game, CardDefinition, CardKind, PostPlayDestination};
use crate::engine::{Action, AnimalPlan, Detail};
use crate::model::{Animal, Config, Game, Space};
use crate::pending::{PendingKind, PendingResolution, Transition};

const REPLAY_FIXTURE: &str = "fixture-private-b165-rotation-seed";
pub(crate) fn seed_explicit_replay_fixture(game: &mut Game) -> Result<(), String> {
    if game.card_set.definition(REPLAY_FIXTURE).is_none() {
        return Ok(());
    }
    let owner = &mut game.public.players[0];
    register_card_field(owner, CardFieldSpec::standard("E070"))?;
    owner.card_fields[0].slots[0] = Some(CardFieldPlanting {
        crop: CardFieldCrop::Grain,
        remaining: 1,
    });
    owner.supply.vegetable = 1;
    Ok(())
}

#[test]
fn game_provider_last_crop_choice_replays_from_an_explicit_test_seed() {
    let mut set = card_set_for_game(4, true);
    assert!(set.definition("B165").is_some() && set.definition("E070").is_none());
    for (id, kind) in [
        ("E070", CardKind::MinorImprovement),
        (REPLAY_FIXTURE, CardKind::MinorImprovement),
    ] {
        set.definitions.push(CardDefinition {
            id: id.into(),
            kind,
            cost: vec![],
            points: 0,
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
            effects: vec![],
        });
    }
    let mut hands = vec![vec!["B165".into(), "E070".into()], vec![], vec![], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| {
            card.kind == kind && !["B165", "E070", REPLAY_FIXTURE].contains(&card.id.as_str())
        });
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                pool.by_ref()
                    .take(7 - usize::from(seat == 0))
                    .map(|card| card.id.clone()),
            );
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 23,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let action = |space, detail| Action { space, detail };
    while !(game.public.round == 4 && game.public.workers_placed.iter().sum::<u8>() == 7) {
        let active = game.public.active_player;
        let first = game.public.workers_placed[active] == 0;
        let next = match (game.public.round, active, first) {
            (1, 0, true) => action(
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "B165".into(),
                },
            ),
            (1, 0, false) => action(
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "E070".into(),
                },
            ),
            _ => {
                let legal = game.legal_spaces();
                let space = [
                    Space::DayLaborer,
                    Space::Fishing,
                    Space::Forest,
                    Space::ClayPit,
                    Space::ReedBank,
                    Space::Grove,
                    Space::Copse,
                    Space::TravelingPlayers,
                    Space::Hollow,
                ]
                .into_iter()
                .find(|s| legal.contains(s))
                .unwrap();
                action(space, Detail::None)
            }
        };
        game.apply(next).unwrap();
    }
    let legal = game.legal_spaces();
    let last = [
        Space::DayLaborer,
        Space::Fishing,
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::Grove,
        Space::Copse,
        Space::TravelingPlayers,
        Space::Hollow,
    ]
    .into_iter()
    .find(|s| legal.contains(s))
    .unwrap();
    let Transition::Paused(open) = game
        .apply_with_decisions(action(last, Detail::None))
        .unwrap()
    else {
        panic!("B165 owner choice");
    };
    assert_eq!(
        open.kind,
        PendingKind::GameProvider {
            fields: vec![GrainField::Card {
                id: "E070".into(),
                slot: 0
            }]
        }
    );
    let mut boars = AnimalPlan::discard_all(Animal::Boar, 1);
    boars.pet = true;
    boars.discard = 0;
    let Transition::Paused(rotation) = game
        .resolve_pending_and_resume(PendingResolution::GameProvider {
            choice: Some(Choice {
                payment: vec![GrainField::Card {
                    id: "E070".into(),
                    slot: 0,
                }],
                boars,
            }),
            refresh_plans: false,
        })
        .unwrap()
    else {
        panic!("last crop must pause");
    };
    assert!(
        matches!(&rotation.kind,PendingKind::GameProviderCropRotation{event} if event.removed_last_good && event.slot_index==0)
    );
    assert_eq!(game.public.players[0].card_fields[0].slots[0], None);
    let bytes = game.save_json().unwrap();
    let restored = Game::load_json(&bytes).unwrap();
    assert_eq!(restored.save_json().unwrap(), bytes);
    let mut forged: serde_json::Value = serde_json::from_str(&bytes).unwrap();
    forged["pending"]["kind"]["event"]["slot_index"] = serde_json::json!(1);
    assert!(Game::load_json(&forged.to_string()).is_err());
    for sow in [false, true] {
        let mut finish = restored.clone();
        assert!(matches!(
            finish
                .resolve_pending_and_resume(PendingResolution::GameProviderCropRotation {
                    sow_vegetable: sow
                })
                .unwrap(),
            Transition::Completed
        ));
        assert_eq!(finish.public.round, 5);
        assert_eq!(
            finish.public.players[0].card_fields[0].slots[0],
            sow.then_some(CardFieldPlanting {
                crop: CardFieldCrop::Vegetable,
                remaining: 1
            })
        );
        let final_bytes = finish.save_json().unwrap();
        assert_eq!(
            Game::load_json(&final_bytes).unwrap().save_json().unwrap(),
            final_bytes
        );
    }
}
