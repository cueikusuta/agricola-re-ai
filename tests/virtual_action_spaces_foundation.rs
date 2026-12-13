//! Integration tests for the Virtual Action Spaces Engine Foundation
//! (`docs/vocab-design/virtual-action-spaces.md`, §8 Plan A):
//! - `Space::ElderBaker` (owner-only archetype: gain 3 grain)
//! - `Space::Chapel` (all-players archetype with optional atomic fee to owner)
//! - `VirtualSpaceAccess`, `VirtualSpaceGrant`, `CardEffect::VirtualActionSpace`
//! - Unified access gate across `available_spaces`, `legal_spaces`, `apply`,
//!   `preview_harvest`, resume, `Game::validate`, `validate_search_public_with_cards`,
//!   and incremental validation (`validation::check_incremental`)
//! - A025 (`first_non_accum_space_used`) and B151 (`passive_shared_space_allowed`) isolation
//! - Save/load/replay determinism and `LOG_VERSION=5` hash invariance

use agricola_re_ai::cards::{
    active_virtual_spaces, verified_basic_card_set, virtual_space_owner_and_access, CardDefinition,
    CardEffect, CardKind, CardSet, PassiveRule, PostPlayDestination, VirtualSpaceAccess,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{validate_search_public_with_cards, Good, Space, LOG_VERSION};
use agricola_re_ai::policy::{DetailPolicy, GreedyPolicy, SimpleDetails, SpacePolicy};
use agricola_re_ai::validation::{check_incremental, Verdict};
use agricola_re_ai::{Config, Game};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

fn fixture_elder_baker() -> CardDefinition {
    CardDefinition {
        id: "FIX_ELDER_BAKER".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::VirtualActionSpace {
            space: Space::ElderBaker,
            access: VirtualSpaceAccess::OwnerOnly,
        }],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    }
}

fn fixture_chapel(fee: Option<(Good, u32)>) -> CardDefinition {
    CardDefinition {
        id: "FIX_CHAPEL".into(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::VirtualActionSpace {
            space: Space::Chapel,
            access: VirtualSpaceAccess::AllPlayers { fee_to_owner: fee },
        }],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    }
}

fn fixture_little_peasant() -> CardDefinition {
    CardDefinition {
        id: "FIX_LITTLE_PEASANT".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Passive {
            rule: PassiveRule::IgnoreOccupationExceptMeetingPlace,
        }],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    }
}

fn fixture_bassinet() -> CardDefinition {
    CardDefinition {
        id: "FIX_BASSINET".into(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Passive {
            rule: PassiveRule::BassinetFirstOccupied,
        }],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    }
}

fn new_game_with_fixtures(
    extra_defs: Vec<CardDefinition>,
    hand0_prefix: &[&str],
    hand1_prefix: &[&str],
) -> Game {
    let mut definitions = verified_basic_card_set(2).expect("base 2p set").definitions;
    for def in extra_defs {
        if !definitions.iter().any(|d| d.id == def.id) {
            definitions.push(def);
        }
    }
    let mut hand0: Vec<String> = hand0_prefix.iter().map(|s| (*s).to_string()).collect();
    let mut hand1: Vec<String> = hand1_prefix.iter().map(|s| (*s).to_string()).collect();
    let count_kind = |hand: &[String], kind: CardKind, defs: &[CardDefinition]| -> usize {
        hand.iter()
            .filter(|id| {
                defs.iter()
                    .find(|d| &d.id == *id)
                    .is_some_and(|d| d.kind == kind)
            })
            .count()
    };
    let mut occ0 = count_kind(&hand0, CardKind::Occupation, &definitions);
    let mut min0 = count_kind(&hand0, CardKind::MinorImprovement, &definitions);
    let mut occ1 = count_kind(&hand1, CardKind::Occupation, &definitions);
    let mut min1 = count_kind(&hand1, CardKind::MinorImprovement, &definitions);
    for def in &definitions {
        if hand0.contains(&def.id) || hand1.contains(&def.id) {
            continue;
        }
        match def.kind {
            CardKind::Occupation => {
                if occ0 < 7 {
                    hand0.push(def.id.clone());
                    occ0 += 1;
                } else if occ1 < 7 {
                    hand1.push(def.id.clone());
                    occ1 += 1;
                }
            }
            CardKind::MinorImprovement => {
                if min0 < 7 {
                    hand0.push(def.id.clone());
                    min0 += 1;
                } else if min1 < 7 {
                    hand1.push(def.id.clone());
                    min1 += 1;
                }
            }
        }
    }
    let set = CardSet { definitions };
    Game::with_cards_and_hands(
        Config {
            players: 2,
            seed: 42,
            ..Config::default()
        },
        set,
        vec![hand0, hand1],
    )
    .expect("create fixture game")
}

#[test]
fn virtual_space_helpers_and_metadata() {
    assert!(Space::ElderBaker.is_virtual());
    assert!(Space::Chapel.is_virtual());
    assert!(!Space::Forest.is_virtual());
    assert!(!Space::TravelingPlayers.is_virtual());

    assert_eq!(Space::ElderBaker.accumulation(), None);
    assert_eq!(Space::Chapel.accumulation(), None);
    assert_eq!(Space::ElderBaker.accumulation_for(4), None);
    assert_eq!(Space::Chapel.accumulation_for(4), None);

    assert_eq!(Space::ElderBaker.virtual_label(), Some("Elder Baker"));
    assert_eq!(Space::Chapel.virtual_label(), Some("Chapel"));
    assert_eq!(Space::Forest.virtual_label(), None);

    assert_eq!(
        serde_json::to_string(&Space::ElderBaker).unwrap(),
        "\"elder_baker\""
    );
    assert_eq!(serde_json::to_string(&Space::Chapel).unwrap(), "\"chapel\"");
}

#[test]
fn owner_only_elder_baker_access_execution_and_validation() {
    let mut g = new_game_with_fixtures(vec![fixture_elder_baker()], &["FIX_ELDER_BAKER"], &[]);

    // Inactive before card is played.
    assert!(active_virtual_spaces(&g.card_set, &g.public.players).is_empty());
    assert_eq!(g.virtual_space_owner_and_access(Space::ElderBaker), None);
    assert!(!g.available_spaces().contains(&Space::ElderBaker));
    assert!(!g.legal_spaces().contains(&Space::ElderBaker));
    assert!(g
        .apply(Action {
            space: Space::ElderBaker,
            detail: Detail::None,
        })
        .is_err());

    // P0 plays FIX_ELDER_BAKER via Lessons.
    g.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "FIX_ELDER_BAKER".into(),
        },
    })
    .expect("P0 plays Elder Baker");

    assert_eq!(
        virtual_space_owner_and_access(&g.card_set, &g.public.players, Space::ElderBaker),
        Some((0, VirtualSpaceAccess::OwnerOnly))
    );
    assert_eq!(g.public.active_player, 1);

    // Non-owner (P1) cannot see or use ElderBaker.
    assert!(!g.virtual_space_accessible(1, Space::ElderBaker));
    assert!(!g.available_spaces().contains(&Space::ElderBaker));
    assert!(!g.legal_spaces().contains(&Space::ElderBaker));
    let hash_before_reject = g.state_hash();
    assert!(g
        .apply(Action {
            space: Space::ElderBaker,
            detail: Detail::None,
        })
        .is_err());
    assert_eq!(g.state_hash(), hash_before_reject);

    // Tampered state where non-owner (P1) used owner-only ElderBaker must fail
    // full validation, search-public validation, AND incremental validation.
    let pre_p1 = g.clone();
    let mut tampered = g.clone();
    tampered.public.used.insert(Space::ElderBaker);
    tampered
        .public
        .space_occupant_owner
        .insert(Space::ElderBaker, 1);
    tampered.public.space_occupants.insert(Space::ElderBaker, 1);
    if tampered.public.used_by_player.len() <= 1 {
        tampered
            .public
            .used_by_player
            .resize_with(2, Default::default);
    }
    tampered.public.used_by_player[1].insert(Space::ElderBaker);
    tampered.public.workers_placed[1] += 1;
    tampered.public.active_player = 0;

    assert!(tampered.validate().is_err());
    assert!(validate_search_public_with_cards(
        &tampered.public,
        tampered.config.players,
        tampered.config.additional_action_space_enabled,
        &tampered.card_set,
    )
    .is_err());
    assert!(matches!(
        check_incremental(&tampered, &pre_p1),
        Verdict::Fail(_)
    ));

    // P1 takes a normal board space (Forest), passing turn back to P0.
    g.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("P1 takes Forest");
    assert_eq!(g.public.active_player, 0);

    // Owner (P0) sees ElderBaker and executes cleanly to gain 3 grain.
    assert!(g.virtual_space_accessible(0, Space::ElderBaker));
    assert!(g.available_spaces().contains(&Space::ElderBaker));
    assert!(g.legal_spaces().contains(&Space::ElderBaker));

    let obs = g.observation(0).expect("observation for P0");
    assert_eq!(
        SimpleDetails.produce(&obs, Space::ElderBaker),
        Some(Action {
            space: Space::ElderBaker,
            detail: Detail::None,
        })
    );
    let mut rng = ChaCha8Rng::seed_from_u64(7);
    assert_eq!(
        GreedyPolicy.select(&obs, &[Space::ElderBaker], &mut rng),
        Some(Space::ElderBaker)
    );

    let grain_before = g.public.players[0].supply.grain;
    g.apply(Action {
        space: Space::ElderBaker,
        detail: Detail::None,
    })
    .expect("P0 uses Elder Baker");
    assert_eq!(g.public.players[0].supply.grain, grain_before + 3);
    assert!(g.public.used.contains(&Space::ElderBaker));
    g.validate().expect("valid state after Elder Baker");
    validate_search_public_with_cards(
        &g.public,
        g.config.players,
        g.config.additional_action_space_enabled,
        &g.card_set,
    )
    .expect("valid search public after Elder Baker");
}

#[test]
fn public_chapel_fee_transfer_affordability_and_atomicity() {
    let mut g = new_game_with_fixtures(
        vec![fixture_chapel(Some((Good::Grain, 1)))],
        &["FIX_CHAPEL"],
        &[],
    );

    // P0 plays FIX_CHAPEL via MeetingPlace.
    g.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "FIX_CHAPEL".into(),
        },
    })
    .expect("P0 plays Chapel");
    assert_eq!(g.public.active_player, 1);

    // P1 has 0 grain: cannot pay the 1-grain fee -> excluded & rejected atomically.
    assert_eq!(g.public.players[1].supply.grain, 0);
    assert!(!g.virtual_space_accessible(1, Space::Chapel));
    assert!(!g.available_spaces().contains(&Space::Chapel));
    assert!(!g.legal_spaces().contains(&Space::Chapel));
    let snapshot_before_fail = g.clone();
    assert!(g
        .apply(Action {
            space: Space::Chapel,
            detail: Detail::None,
        })
        .is_err());
    assert_eq!(g.state_hash(), snapshot_before_fail.state_hash());
    assert_eq!(g.public.players[0].supply.grain, 0);
    assert_eq!(g.public.players[1].bonus_points, 0);

    // Give P1 1 grain: now P1 can use Chapel and atomically pays 1 grain to P0.
    g.public.players[1].supply.grain = 1;
    assert!(g.virtual_space_accessible(1, Space::Chapel));
    assert!(g.available_spaces().contains(&Space::Chapel));
    assert!(g.legal_spaces().contains(&Space::Chapel));

    let p0_grain_before = g.public.players[0].supply.grain;
    let p1_bonus_before = g.public.players[1].bonus_points;
    g.apply(Action {
        space: Space::Chapel,
        detail: Detail::None,
    })
    .expect("P1 uses Chapel with fee");
    assert_eq!(g.public.players[1].supply.grain, 0);
    assert_eq!(g.public.players[0].supply.grain, p0_grain_before + 1);
    assert_eq!(g.public.players[1].bonus_points, p1_bonus_before + 1);
    assert!(g.public.used.contains(&Space::Chapel));
    g.validate().expect("valid state after P1 Chapel");

    // 1-per-round occupation: P0 cannot use Chapel in the same round.
    assert_eq!(g.public.active_player, 0);
    assert!(!g.available_spaces().contains(&Space::Chapel));
    assert!(!g.legal_spaces().contains(&Space::Chapel));
    assert!(g
        .apply(Action {
            space: Space::Chapel,
            detail: Detail::None,
        })
        .is_err());

    // Finish round 1 so round 2 starts and resets occupation.
    g.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("P0 finishes round 1");
    g.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .expect("P1 finishes round 1");

    assert_eq!(g.public.round, 2);
    assert!(!g.public.used.contains(&Space::Chapel));

    // In round 2, owner (P0) has 0 grain and uses Chapel for free!
    assert_eq!(g.public.active_player, 0);
    g.public.players[0].supply.grain = 0;
    assert!(g.virtual_space_accessible(0, Space::Chapel));
    assert!(g.available_spaces().contains(&Space::Chapel));
    let p0_bonus_before = g.public.players[0].bonus_points;
    g.apply(Action {
        space: Space::Chapel,
        detail: Detail::None,
    })
    .expect("P0 uses own Chapel for free");
    assert_eq!(g.public.players[0].bonus_points, p0_bonus_before + 1);
    assert_eq!(g.public.players[0].supply.grain, 0);
    g.validate().expect("valid state after P0 free Chapel");
}

#[test]
fn virtual_space_excluded_from_a025_and_b151() {
    let mut g = new_game_with_fixtures(
        vec![
            fixture_chapel(None),
            fixture_bassinet(),
            fixture_little_peasant(),
        ],
        &["FIX_CHAPEL"],
        &["FIX_BASSINET", "FIX_LITTLE_PEASANT"],
    );

    // Put FIX_CHAPEL in play for P0, and FIX_BASSINET + FIX_LITTLE_PEASANT in play for P1
    // (P1 is in a 2-room wooden house, so B151 Little Peasant is active).
    g.cards.hands[0].retain(|id| id != "FIX_CHAPEL");
    g.public.players[0].played_cards.push("FIX_CHAPEL".into());
    g.cards.hands[1].retain(|id| id != "FIX_BASSINET" && id != "FIX_LITTLE_PEASANT");
    g.public.players[1].played_cards.push("FIX_BASSINET".into());
    g.public.players[1]
        .played_cards
        .push("FIX_LITTLE_PEASANT".into());

    // P0 uses Chapel as the very first action of the work phase.
    g.apply(Action {
        space: Space::Chapel,
        detail: Detail::None,
    })
    .expect("P0 uses Chapel");

    // A025 protection: virtual space must NOT pollute `first_non_accum_space_used`.
    assert_eq!(g.public.first_non_accum_space_used, None);

    // B151 protection: P1 (with Little Peasant active) must NOT be able to share Chapel.
    assert_eq!(g.public.active_player, 1);
    assert!(!g.available_spaces().contains(&Space::Chapel));
    assert!(!g.legal_spaces().contains(&Space::Chapel));
    assert!(g
        .apply(Action {
            space: Space::Chapel,
            detail: Detail::None,
        })
        .is_err());

    // P1 uses DayLaborer -> that IS a non-accumulating board space, so A025 records it.
    g.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .expect("P1 uses DayLaborer");
    assert_eq!(g.public.first_non_accum_space_used, Some(Space::DayLaborer));
}

#[test]
fn save_load_replay_determinism_and_v5_hash_invariance() {
    assert_eq!(LOG_VERSION, 5);

    // 1. Games without virtual spaces keep deterministic LOG_VERSION=5 hashes.
    let g_plain_a = Game::new(Config {
        players: 2,
        seed: 99,
        ..Config::default()
    });
    let g_plain_b = Game::new(Config {
        players: 2,
        seed: 99,
        ..Config::default()
    });
    assert_eq!(g_plain_a.state_hash(), g_plain_b.state_hash());
    let json_plain = g_plain_a.save_json().expect("save plain");
    let loaded_plain = Game::load_json(&json_plain).expect("load plain");
    assert_eq!(loaded_plain.state_hash(), g_plain_a.state_hash());

    // 2. Game using virtual spaces saves, loads, and replays with identical state_hash.
    let mut g = new_game_with_fixtures(
        vec![fixture_elder_baker(), fixture_chapel(Some((Good::Food, 1)))],
        &["FIX_ELDER_BAKER", "FIX_CHAPEL"],
        &[],
    );
    g.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "FIX_ELDER_BAKER".into(),
        },
    })
    .expect("play ElderBaker");
    g.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("P1 Forest");
    g.apply(Action {
        space: Space::ElderBaker,
        detail: Detail::None,
    })
    .expect("P0 ElderBaker");

    let expected_hash = g.state_hash();
    let saved = g.save_json().expect("save game with virtual spaces");
    let loaded = Game::load_json(&saved).expect("load & replay game with virtual spaces");
    assert_eq!(loaded.state_hash(), expected_hash);
    loaded.validate().expect("replayed game validates");
}
