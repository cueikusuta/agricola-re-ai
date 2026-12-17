//! Scenario tests for E077 根掘り鍬 (Mattock) and E089 厩大工 (Stallwright).

use agricola_re_ai::card_events::dispatch_play;
use agricola_re_ai::cards::{
    after_worker, verified_band_e_cards, verified_basic_card_set, CardDefinition, CardEffect,
    CardKind, CardSet, CardState, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Player, Space};
use agricola_re_ai::registry::build_default_registry;
use std::collections::{BTreeMap, BTreeSet};

fn e_card(id: &str) -> CardDefinition {
    verified_band_e_cards()
        .into_iter()
        .find(|card| card.id == id)
        .unwrap_or_else(|| panic!("{id} must be defined in verified_band_e_cards"))
}

fn occ_def(id: &str) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn minor_def(id: &str) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn stable_count(player: &Player) -> usize {
    player.farm.iter().filter(|cell| cell.stable).count()
}

fn dispatch_card_play(set: &CardSet, player: &mut Player, new_card_id: &str, is_imp: bool) {
    let mut cards = CardState {
        hands: vec![vec![new_card_id.to_owned()], vec![]],
        ..Default::default()
    };
    player.played_cards.push(new_card_id.to_owned());
    let mut players = vec![player.clone(), Player::new(1, 0)];
    let mut market = vec![];
    let mut well_schedule = BTreeMap::new();
    let used = BTreeSet::new();
    let mut budget = 100;
    let mut card_uses = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    let mut pending = None;

    dispatch_play(
        set,
        0,
        new_card_id,
        0,
        &mut cards,
        &mut players,
        &mut market,
        &mut well_schedule,
        1,
        &used,
        &mut budget,
        &mut card_uses,
        &card_use_limits,
        &mut pending,
        is_imp,
    )
    .expect("dispatch_play must succeed");

    *player = players.remove(0);
}

#[test]
fn e077_metadata_registry_and_preset_exclusion() {
    let card = e_card("E077");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Wood, 1)]);
    assert_eq!(card.points, 0);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);

    let registry = build_default_registry().expect("default registry must build");
    assert!(
        registry.to_card_set().definition("E077").is_some(),
        "E077 must be registered in default registry"
    );

    let preset = verified_basic_card_set(2).expect("2p preset must build");
    assert!(
        preset.definition("E077").is_none(),
        "E077 must stay out of the 2-player A/B preset"
    );
}

#[test]
fn e077_gains_one_clay_on_reed_and_stone_spaces_only() {
    let set = CardSet {
        definitions: vec![e_card("E077")],
    };
    let mut player = Player::new(0, 0);
    player.played_cards.push("E077".into());

    // E077-reed-space & E077-stone-space: ReedBank, WesternQuarry, EasternQuarry, ResourceMarket
    for (idx, space) in [
        Space::ReedBank,
        Space::WesternQuarry,
        Space::EasternQuarry,
        Space::ResourceMarket,
    ]
    .into_iter()
    .enumerate()
    {
        after_worker(&set, &mut player, space).unwrap();
        assert_eq!(
            player.supply.clay,
            (idx + 1) as u32,
            "E077 must grant +1 clay after {space:?}"
        );
    }

    // E077-other-space: Forest, ClayPit, DayLaborer, GrainSeeds do not trigger E077
    for space in [
        Space::Forest,
        Space::ClayPit,
        Space::DayLaborer,
        Space::GrainSeeds,
    ] {
        after_worker(&set, &mut player, space).unwrap();
    }
    assert_eq!(
        player.supply.clay, 4,
        "non-reed/stone spaces must not grant clay"
    );
}

#[test]
fn e077_end_to_end_engine_reed_bank_and_resource_market() {
    let set = build_default_registry()
        .expect("default registry must build")
        .to_card_set();
    let config = Config {
        players: 4,
        seed: 77,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, set).expect("game must initialize");
    game.public.active_player = 0;
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "E077");
    }
    game.cards.undealt.retain(|id| id != "E077");
    game.public.players[0].played_cards.push("E077".into());

    // Take ReedBank: gets accumulated reed + 1 clay from E077.
    let clay_before = game.public.players[0].supply.clay;
    game.apply(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .expect("ReedBank must succeed");
    assert_eq!(game.public.players[0].supply.clay, clay_before + 1);
    assert_eq!(
        game.public.players[1].supply.clay, 0,
        "other players must not gain clay from E077"
    );

    // Advance back to player 0 and take 4p ResourceMarket (gives both reed AND stone -> still +1 clay).
    game.public.active_player = 0;
    let clay_before_rm = game.public.players[0].supply.clay;
    game.apply(Action {
        space: Space::ResourceMarket,
        detail: Detail::None,
    })
    .expect("ResourceMarket must succeed");
    assert_eq!(
        game.public.players[0].supply.clay,
        clay_before_rm + 1,
        "4p ResourceMarket grants both reed and stone but E077 triggers once (+1 clay)"
    );
}

#[test]
fn e089_metadata_registry_and_preset_exclusion() {
    let card = e_card("E089");
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(
        card.effects,
        vec![CardEffect::AfterOccupationBuildStableAtCounts {
            counts: vec![2, 3, 5, 7],
            wood_cost: 0,
        }]
    );

    let registry = build_default_registry().expect("default registry must build");
    assert!(
        registry.to_card_set().definition("E089").is_some(),
        "E089 must be registered in default registry"
    );

    let preset = verified_basic_card_set(2).expect("2p preset must build");
    assert!(
        preset.definition("E089").is_none(),
        "E089 must stay out of the 2-player A/B preset"
    );
}

#[test]
fn e089_builds_free_stable_on_2nd_3rd_5th_7th_occupation_only() {
    let set = CardSet {
        definitions: vec![
            e_card("E089"),
            occ_def("occ1"),
            occ_def("occ2"),
            occ_def("occ3"),
            occ_def("occ4"),
            occ_def("occ5"),
            occ_def("occ6"),
            minor_def("minor1"),
        ],
    };
    let mut player = Player::new(0, 0);
    assert_eq!(stable_count(&player), 0);

    // 1st occupation: E089 itself -> count = 1 -> no stable.
    dispatch_card_play(&set, &mut player, "E089", false);
    assert_eq!(
        stable_count(&player),
        0,
        "1st occupation must not build stable"
    );

    // Playing a minor improvement must not trigger E089.
    dispatch_card_play(&set, &mut player, "minor1", true);
    assert_eq!(
        stable_count(&player),
        0,
        "minor improvement must not trigger E089"
    );

    // 2nd occupation (E089-2nd-occupation) -> +1 free stable (total 1).
    dispatch_card_play(&set, &mut player, "occ1", false);
    assert_eq!(
        stable_count(&player),
        1,
        "2nd occupation must build 1st stable"
    );

    // 3rd occupation (E089-3rd-occupation) -> +1 free stable (total 2).
    dispatch_card_play(&set, &mut player, "occ2", false);
    assert_eq!(
        stable_count(&player),
        2,
        "3rd occupation must build 2nd stable"
    );

    // 4th occupation (E089-4th-occupation) -> no stable (still 2).
    dispatch_card_play(&set, &mut player, "occ3", false);
    assert_eq!(
        stable_count(&player),
        2,
        "4th occupation must not build stable"
    );

    // 5th occupation (E089-5th-occupation) -> +1 free stable (total 3).
    dispatch_card_play(&set, &mut player, "occ4", false);
    assert_eq!(
        stable_count(&player),
        3,
        "5th occupation must build 3rd stable"
    );

    // 6th occupation -> no stable (still 3).
    dispatch_card_play(&set, &mut player, "occ5", false);
    assert_eq!(
        stable_count(&player),
        3,
        "6th occupation must not build stable"
    );

    // 7th occupation (E089-7th-occupation) -> +1 free stable (total 4).
    dispatch_card_play(&set, &mut player, "occ6", false);
    assert_eq!(
        stable_count(&player),
        4,
        "7th occupation must build 4th stable"
    );
    assert_eq!(player.supply.wood, 0, "stables must be free (0 wood cost)");
}

#[test]
fn e089_triggers_when_played_as_2nd_occupation_and_respects_4_stable_cap() {
    let set = CardSet {
        definitions: vec![e_card("E089"), occ_def("occ1"), occ_def("occ2")],
    };
    let mut player = Player::new(0, 0);

    // Play occ1 as 1st occupation, then E089 itself as 2nd occupation.
    dispatch_card_play(&set, &mut player, "occ1", false);
    assert_eq!(stable_count(&player), 0);
    dispatch_card_play(&set, &mut player, "E089", false);
    assert_eq!(
        stable_count(&player),
        1,
        "E089 played as 2nd occupation must immediately build 1 free stable"
    );

    // Fill farm to 4 stables, then play 3rd occupation -> play succeeds without exceeding cap.
    for cell_idx in [1, 2, 3, 4] {
        if stable_count(&player) < 4 && !player.farm[cell_idx].stable {
            player.farm[cell_idx].stable = true;
        }
    }
    assert_eq!(stable_count(&player), 4);
    dispatch_card_play(&set, &mut player, "occ2", false);
    assert_eq!(
        stable_count(&player),
        4,
        "3rd occupation with 4 stables already built must succeed gracefully"
    );
}

#[test]
fn e089_end_to_end_engine_lessons_play() {
    let mut set = verified_basic_card_set(2).expect("2p preset must build");
    set.definitions.push(e_card("E089"));
    set.definitions.push(occ_def("occ1"));
    let config = Config {
        players: 2,
        seed: 89,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, set).expect("game must initialize");
    game.public.active_player = 0;
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "E089" && id != "occ1");
    }
    game.cards.undealt.retain(|id| id != "E089" && id != "occ1");
    game.public.players[0].played_cards.push("occ1".into());
    game.public.players[0].supply.food = 2;
    game.cards.hands[0].push("E089".into());

    // Play E089 via Lessons as the 2nd occupation -> 1 free stable built.
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "E089".into(),
        },
    })
    .expect("playing E089 as 2nd occupation must succeed");
    assert_eq!(stable_count(&game.public.players[0]), 1);
    assert_eq!(game.public.players[0].supply.wood, 0);
}
