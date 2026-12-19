//! t_45273004 アクションスペース使用時トリガー章（単純追加資源獲得 16 枚）の
//! うち、本 PR で実装した 9 枚 (B040/B112/B156/C121/D055/D141/D144/E121/E137)
//! のテスト。
//!
//! Direct cases drive the production dispatcher
//! (`dispatch_after_worker_with_previous`); the three E2E cases drive the real
//! `Game::apply` work path (Lessons play + worker placement) so the on-play
//! grants and the post-work chain are pinned end to end. The remaining 7
//! cards of the task (A124/A126/B120/C160/E105: before-worker dispatch +
//! choice pause; B056: worker-on-space prerequisite; D083: alternative cost)
//! are deferred to follow-up card t_3a93d479.

use agricola_re_ai::card_events::dispatch_after_worker_with_previous;
use agricola_re_ai::cards::{
    verified_band_a_cards, verified_band_b_cards, verified_band_c_cards, verified_band_d_cards,
    verified_band_e_cards, verified_basic_card_set, CardKind, CardRequirement, CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Player, RoundCard, Space};
use agricola_re_ai::pending::{PendingDecision, Transition};
use std::collections::{BTreeMap, BTreeSet};

fn batch_set() -> CardSet {
    let mut definitions = verified_band_a_cards();
    definitions.extend(verified_band_b_cards());
    definitions.extend(verified_band_c_cards());
    definitions.extend(verified_band_d_cards());
    definitions.extend(verified_band_e_cards());
    CardSet { definitions }
}

/// Owner of `played` places on `space`; return the owner's state after the
/// production after-worker scan. The post-action accumulations start empty
/// (accumulation spaces pay out everything), and the plain AfterWorkerGain
/// rows read no snapshot, so the neutral threading matches the engine.
fn resolve(space: Space, played: &[&str]) -> Player {
    resolve_revealed(space, played, &[], 1)
}

/// Same scan with the round-card reveal list (indexed by round - 1) and the
/// acting round: B112's pre-harvest predicate and D144's round-4 row read
/// both.
fn resolve_revealed(space: Space, played: &[&str], revealed: &[RoundCard], round: u8) -> Player {
    let (transition, pending, player) = dispatch_raw(space, played, revealed, round, false);
    assert_eq!(transition, Transition::Completed);
    assert!(pending.is_none(), "simple gains must not pause");
    player
}

/// Raw scan returning the transition and any paused decision, for the
/// choice cards (B156) whose post-work pause is part of the contract.
fn dispatch_raw(
    space: Space,
    played: &[&str],
    revealed: &[RoundCard],
    round: u8,
    offer_trigger_order: bool,
) -> (Transition, Option<PendingDecision>, Player) {
    let set = batch_set();
    let mut players = vec![Player::new(0, 0)];
    players[0].played_cards = played.iter().map(|s| (*s).to_owned()).collect();
    let mut cards = agricola_re_ai::cards::CardState::default();
    let mut market = Vec::new();
    let mut well = BTreeMap::new();
    let used: BTreeSet<Space> = BTreeSet::new();
    let mut accumulations: BTreeMap<Space, u32> = BTreeMap::new();
    let animal_accumulations: BTreeMap<Space, u32> = BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    let mut well_schedule = BTreeMap::new();
    let transition = dispatch_after_worker_with_previous(
        &set,
        0,
        space,
        None,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        round,
        0,
        &used,
        &mut accumulations,
        &animal_accumulations,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        offer_trigger_order,
        &mut well_schedule,
        None,
        None,
        None,
        0,
        revealed.to_vec(),
    )
    .expect("after-worker dispatch resolves");
    (transition, pending, players.remove(0))
}

fn gain_of(player: &Player, good: Good) -> u32 {
    player.supply.get(good)
}

// --- B040 醸造所の池 (Brewery Pond) ---------------------------------------

#[test]
fn b040_fishing_and_reed_bank_pay_grain_and_wood() {
    for space in [Space::Fishing, Space::ReedBank] {
        let player = resolve(space, &["B040"]);
        assert_eq!(gain_of(&player, Good::Grain), 1, "{space:?} grain");
        assert_eq!(gain_of(&player, Good::Wood), 1, "{space:?} wood");
        // The paired payout gives only grain and wood.
        assert_eq!(gain_of(&player, Good::Food), 0);
        assert_eq!(gain_of(&player, Good::Clay), 0);
        assert_eq!(gain_of(&player, Good::Reed), 0);
        assert_eq!(gain_of(&player, Good::Stone), 0);
    }
}

#[test]
fn b040_paired_gain_does_not_offer_a_fake_resolution_order() {
    for space in [Space::Fishing, Space::ReedBank] {
        let (transition, pending, owner) = dispatch_raw(space, &["B040"], &[], 13, true);
        assert_eq!(
            transition,
            Transition::Completed,
            "one printed effect on {space:?}"
        );
        assert!(pending.is_none());
        assert_eq!((owner.supply.grain, owner.supply.wood), (1, 1));
    }
}

#[test]
fn b040_keeps_a_real_order_choice_with_another_printed_card() {
    let (transition, _, _) = dispatch_raw(Space::Fishing, &["B040", "D144"], &[], 13, true);
    let Transition::Paused(decision) = transition else {
        panic!("two cards are two separate effects")
    };
    let agricola_re_ai::pending::PendingKind::ChooseTriggerOrder { triggers, .. } = &decision.kind
    else {
        panic!("expected optional order with D144")
    };
    assert_eq!(
        triggers
            .iter()
            .map(|(card, _, _)| card.as_str())
            .collect::<Vec<_>>(),
        ["B040", "D144"]
    );
}

#[test]
fn b040_stays_silent_on_other_spaces() {
    for space in [Space::DayLaborer, Space::Forest, Space::MeetingPlace] {
        let player = resolve(space, &["B040"]);
        assert_eq!(gain_of(&player, Good::Grain), 0, "{space:?}");
        assert_eq!(gain_of(&player, Good::Wood), 0, "{space:?}");
    }
}

#[test]
fn b040_only_the_owners_own_use_triggers() {
    let set = batch_set();
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    players[1].played_cards.push("B040".to_owned());
    let mut cards = agricola_re_ai::cards::CardState::default();
    let mut market = Vec::new();
    let mut well = BTreeMap::new();
    let used: BTreeSet<Space> = BTreeSet::new();
    let mut accumulations: BTreeMap<Space, u32> = BTreeMap::new();
    let animal_accumulations: BTreeMap<Space, u32> = BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    let mut well_schedule = BTreeMap::new();
    dispatch_after_worker_with_previous(
        &set,
        0,
        Space::Fishing,
        None,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        1,
        0,
        &used,
        &mut accumulations,
        &animal_accumulations,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        false,
        &mut well_schedule,
        None,
        None,
        None,
        0,
        Vec::new(),
    )
    .expect("after-worker dispatch resolves");
    assert_eq!(gain_of(&players[1], Good::Grain), 0, "other player's use");
    assert_eq!(gain_of(&players[1], Good::Wood), 0, "other player's use");
}

#[test]
fn b040_definition_shape_matches_the_printed_card() {
    let card = batch_set()
        .definitions
        .into_iter()
        .find(|card| card.id == "B040")
        .expect("B040 defined");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, -1, "printed -1 victory point");
    assert!(matches!(
        card.effects.first(),
        Some(agricola_re_ai::cards::CardEffect::Prerequisite {
            rule: CardRequirement::MinimumOccupations(2)
        })
    ));
}

// --- C121 陶土こね (Clay Kneader) -----------------------------------------

#[test]
fn c121_seed_spaces_pay_one_clay_each() {
    for space in [Space::GrainSeeds, Space::VegetableSeeds] {
        let player = resolve(space, &["C121"]);
        assert_eq!(gain_of(&player, Good::Clay), 1, "{space:?} clay");
        assert_eq!(gain_of(&player, Good::Wood), 0, "{space:?} no wood");
    }
}

#[test]
fn c121_non_seed_spaces_pay_nothing() {
    let player = resolve(Space::DayLaborer, &["C121"]);
    assert_eq!(gain_of(&player, Good::Clay), 0);
    assert_eq!(gain_of(&player, Good::Wood), 0);
}

// --- D055 新しい市場 (New Market) ------------------------------------------

#[test]
fn d055_stage34_round_cards_pay_one_food_each() {
    for space in [
        Space::VegetableSeeds,
        Space::PigMarket,
        Space::CattleMarket,
        Space::EasternQuarry,
    ] {
        let player = resolve(space, &["D055"]);
        assert_eq!(gain_of(&player, Good::Food), 1, "{space:?} food");
    }
}

#[test]
fn d055_base_spaces_and_untouched_spaces_pay_nothing() {
    for space in [Space::MeetingPlace, Space::DayLaborer, Space::Forest] {
        let player = resolve(space, &["D055"]);
        assert_eq!(gain_of(&player, Good::Food), 0, "{space:?}");
    }
}

// --- D141 種屋 (Seed Seller) -----------------------------------------------

#[test]
fn d141_grain_seeds_pays_one_grain() {
    let player = resolve(Space::GrainSeeds, &["D141"]);
    assert_eq!(gain_of(&player, Good::Grain), 1);
}

#[test]
fn d141_vegetable_seeds_pays_nothing() {
    let player = resolve(Space::VegetableSeeds, &["D141"]);
    assert_eq!(gain_of(&player, Good::Grain), 0);
}

// --- E121 丘の耕作者 (Hill Cultivator) -------------------------------------

#[test]
fn e121_grain_seeds_two_clay_vegetable_seeds_three_clay() {
    let player = resolve(Space::GrainSeeds, &["E121"]);
    assert_eq!(gain_of(&player, Good::Clay), 2, "grain seeds row");
    let player = resolve(Space::VegetableSeeds, &["E121"]);
    assert_eq!(gain_of(&player, Good::Clay), 3, "vegetable seeds row");
    let player = resolve(Space::DayLaborer, &["E121"]);
    assert_eq!(gain_of(&player, Good::Clay), 0, "other spaces stay silent");
}

// --- E137 亜麻農家 (Flax Farmer) -------------------------------------------

#[test]
fn e137_reed_bank_grain_and_grain_seeds_reed() {
    let player = resolve(Space::ReedBank, &["E137"]);
    assert_eq!(gain_of(&player, Good::Grain), 1, "reed bank row");
    assert_eq!(gain_of(&player, Good::Reed), 0);
    let player = resolve(Space::GrainSeeds, &["E137"]);
    assert_eq!(gain_of(&player, Good::Reed), 1, "grain seeds row");
    assert_eq!(gain_of(&player, Good::Grain), 0);
    let player = resolve(Space::Fishing, &["E137"]);
    assert_eq!(gain_of(&player, Good::Grain), 0);
    assert_eq!(gain_of(&player, Good::Reed), 0);
}

// --- E2E: real Game::apply path (Lessons play + worker placement) ----------

/// Two-player game with `id` in seat 0's hand on top of the verified base set.
fn game_with_card_in_hand(id: &str) -> Game {
    let mut set = verified_basic_card_set(2).expect("two-player base set");
    let definition = batch_set()
        .definitions
        .into_iter()
        .find(|card| card.id == id)
        .unwrap_or_else(|| panic!("{id} must be defined in the band pools"));
    let is_occupation = definition.kind == CardKind::Occupation;
    set.definitions.push(definition);
    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation && card.id != id)
        .map(|card| card.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement && card.id != id)
        .map(|card| card.id.clone())
        .collect();
    // The engine's two-player deal is seven occupations + seven minors per
    // seat. A minor `id` rides in the minors slot (occupations stay at seven
    // from the pool), an occupation `id` rides in the occupations slot.
    let hands = if is_occupation {
        vec![
            [
                vec![id.to_owned()],
                occupations[..6].to_vec(),
                minors[..7].to_vec(),
            ]
            .concat(),
            [occupations[6..13].to_vec(), minors[7..14].to_vec()].concat(),
        ]
    } else {
        vec![
            [
                occupations[..7].to_vec(),
                vec![id.to_owned()],
                minors[..6].to_vec(),
            ]
            .concat(),
            [occupations[7..14].to_vec(), minors[7..14].to_vec()].concat(),
        ]
    };
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("game setup")
}

fn seed_seller_game(players: usize, set: CardSet) -> Game {
    let choose = |kind| {
        set.definitions
            .iter()
            .filter(|card| card.id != "D141" && card.kind == kind)
            .map(|card| card.id.clone())
            .collect::<Vec<_>>()
    };
    let mut occupations = choose(CardKind::Occupation);
    occupations.insert(0, "D141".into());
    let minors = choose(CardKind::MinorImprovement);
    let hands = (0..players)
        .map(|seat| {
            let first = seat * 7;
            occupations[first..first + 7]
                .iter()
                .chain(&minors[first..first + 7])
                .cloned()
                .collect()
        })
        .collect();
    Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed: 7,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

fn play_seed_seller_and_use_seeds(mut game: Game) -> Game {
    let before = game.public.players[0].supply.grain;
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D141".into(),
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.grain, before + 1);
    for space in [Space::DayLaborer, Space::Forest, Space::ReedBank]
        .into_iter()
        .take(game.public.players.len() - 1)
    {
        assert_ne!(game.public.active_player, 0);
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.active_player, 0);
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.grain, before + 3);
    for other in &game.public.players[1..] {
        assert_eq!(other.supply.grain, 0);
    }
    let saved = game.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
    game
}

#[test]
fn e2e_d141_play_grants_grain_then_seed_use_grants_again() {
    use agricola_re_ai::cards::card_set_for_game;
    assert!(card_set_for_game(2, true).definition("D141").is_none());
    assert!(verified_basic_card_set(2)
        .unwrap()
        .definition("D141")
        .is_none());
    let mut invalid = verified_basic_card_set(2).unwrap();
    invalid.definitions.push(
        card_set_for_game(3, true)
            .definition("D141")
            .unwrap()
            .clone(),
    );
    assert!(invalid.validate(2).unwrap_err().contains("card D141"));
    for players in 3..=4 {
        let set = card_set_for_game(players, true);
        assert_eq!(
            set.definitions
                .iter()
                .filter(|card| card.id == "D141")
                .count(),
            1
        );
        play_seed_seller_and_use_seeds(seed_seller_game(players, set));
    }
}

#[test]
fn e2e_d141_already_saved_two_player_games_keep_their_original_card_definition() {
    // Old v5 logs include the original unguarded card definition. Preserve
    // this existing 2p game without putting D141 into newly dealt 2p pools.
    let mut set = verified_basic_card_set(2).unwrap();
    let mut previous = batch_set().definition("D141").unwrap().clone();
    previous.effects.retain(|effect| {
        !matches!(
            effect,
            agricola_re_ai::cards::CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(_),
            }
        )
    });
    set.definitions.push(previous);
    play_seed_seller_and_use_seeds(seed_seller_game(2, set));
}

#[test]
fn e2e_c121_play_grants_wood_and_clay_then_seed_use_grants_clay() {
    let mut game = game_with_card_in_hand("C121");
    let (wood, clay) = (
        game.public.players[0].supply.wood,
        game.public.players[0].supply.clay,
    );
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C121".to_owned(),
        },
    })
    .expect("C121 play");
    assert_eq!(game.public.players[0].supply.wood, wood + 1, "on-play wood");
    assert_eq!(game.public.players[0].supply.clay, clay + 2, "on-play clay");
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .expect("opponent day laborer");
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .expect("owner takes Grain Seeds");
    assert_eq!(
        game.public.players[0].supply.clay,
        clay + 2 + 1,
        "seed-space clay grant"
    );
}

#[test]
fn e2e_b040_play_rejected_below_two_occupations() {
    let mut game = game_with_card_in_hand("B040");
    let result = game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "B040".to_owned(),
        },
    });
    assert!(
        result.is_err(),
        "prerequisite 2+ occupations must gate play"
    );
}

// --- B112 サイロ番 (Silokeeper) -------------------------------------------
// Stage structure (RoundCard::stage): rounds 1-4 hold one of
// {MajorImprovement, Fencing, GrainUtilization, SheepMarket} each (shuffled
// within the stage); the first harvest ends round 4, so from round 5 the
// round-4 card is the "revealed immediately before the most recent completed
// harvest" card. Stage 2 (rounds 5-7: FamilyGrowthWithRoom /
// HouseRedevelopment / WesternQuarry) takes over from round 8.

#[test]
fn b112_round4_card_pays_grain_after_first_harvest() {
    let revealed = [
        RoundCard::MajorImprovement,
        RoundCard::Fencing,
        RoundCard::GrainUtilization,
        RoundCard::SheepMarket,
    ];
    let player = resolve_revealed(Space::SheepMarket, &["B112"], &revealed, 5);
    assert_eq!(
        gain_of(&player, Good::Grain),
        1,
        "round-4 card grants grain"
    );
}

#[test]
fn b112_ignores_earlier_stage_cards_and_unfinished_harvests() {
    let revealed = [
        RoundCard::MajorImprovement,
        RoundCard::Fencing,
        RoundCard::GrainUtilization,
        RoundCard::SheepMarket,
    ];
    // The round-2 card is not the pre-harvest card in round 5.
    let player = resolve_revealed(Space::Fencing, &["B112"], &revealed, 5);
    assert_eq!(gain_of(&player, Good::Grain), 0);
    // No completed harvest yet in round 4: even the just-revealed round-4
    // card pays nothing ("一番最近終わった収穫の直前に公開された" has no
    // referent before the first harvest ends).
    let player = resolve_revealed(Space::SheepMarket, &["B112"], &revealed, 4);
    assert_eq!(gain_of(&player, Good::Grain), 0);
}

#[test]
fn b112_follows_the_latest_completed_harvest() {
    // Stage 2's last slot (round 7) holds FamilyGrowthWithRoom in this
    // shuffle; from round 8 it — not the round-4 card — is the trigger.
    let revealed = vec![
        RoundCard::MajorImprovement,
        RoundCard::Fencing,
        RoundCard::GrainUtilization,
        RoundCard::SheepMarket,
        RoundCard::HouseRedevelopment,
        RoundCard::WesternQuarry,
        RoundCard::FamilyGrowthWithRoom,
    ];
    let player = resolve_revealed(Space::FamilyGrowthWithRoom, &["B112"], &revealed, 8);
    assert_eq!(
        gain_of(&player, Good::Grain),
        1,
        "round-7 card grants grain"
    );
    // The round-4 card stopped being the trigger once a later harvest ended.
    let player = resolve_revealed(Space::SheepMarket, &["B112"], &revealed, 8);
    assert_eq!(gain_of(&player, Good::Grain), 0);
}

// --- B156 倉庫番 (Storehouse Keeper) ---------------------------------------

#[test]
fn b156_resource_market_pauses_with_clay_or_grain_choice() {
    let (transition, _, _) = dispatch_raw(Space::ResourceMarket, &["B156"], &[], 1, false);
    let Transition::Paused(decision) = transition else {
        panic!("B156 must pause on the Resource Market, got {transition:?}");
    };
    let agricola_re_ai::pending::PendingKind::ChooseGain {
        source_card,
        options,
    } = &decision.kind
    else {
        panic!("B156 pauses as ChooseGain, got {:?}", decision.kind);
    };
    assert_eq!(source_card, "B156");
    assert_eq!(options.len(), 2);
    assert!(options
        .iter()
        .any(|o| o.good == Good::Clay && o.amount == 1));
    assert!(options
        .iter()
        .any(|o| o.good == Good::Grain && o.amount == 1));
}

#[test]
fn b156_other_spaces_do_not_pause() {
    for space in [Space::Fishing, Space::SheepMarket, Space::DayLaborer] {
        let (transition, pending, player) = dispatch_raw(space, &["B156"], &[], 1, false);
        assert_eq!(transition, Transition::Completed, "{space:?}");
        assert!(pending.is_none(), "{space:?}");
        assert_eq!(gain_of(&player, Good::Clay), 0);
        assert_eq!(gain_of(&player, Good::Grain), 0);
    }
}

// --- D144 水辺の労働者 (Water Worker) --------------------------------------

#[test]
fn d144_water_spaces_pay_one_reed_each() {
    for space in [Space::Fishing, Space::ReedBank, Space::DayLaborer] {
        let player = resolve_revealed(space, &["D144"], &[], 1);
        assert_eq!(gain_of(&player, Good::Reed), 1, "{space:?} reed");
    }
}

#[test]
fn d144_round4_space_pays_reed() {
    // Stage-1 shuffle with SheepMarket in the round-4 slot: using it in
    // round 4 pays the dynamic row's reed.
    let revealed = [
        RoundCard::MajorImprovement,
        RoundCard::Fencing,
        RoundCard::GrainUtilization,
        RoundCard::SheepMarket,
    ];
    let player = resolve_revealed(Space::SheepMarket, &["D144"], &revealed, 4);
    assert_eq!(gain_of(&player, Good::Reed), 1, "round-4 card reed");
    // A different stage-1 card is not the round-4 card: no dynamic reed.
    let player = resolve_revealed(Space::MajorImprovement, &["D144"], &revealed, 4);
    assert_eq!(gain_of(&player, Good::Reed), 0);
    // The space's identity persists: "4ラウンド目のアクションスペース" names
    // the space revealed in round 4, which stays usable in later rounds, so
    // using it in round 5 still pays the row.
    let player = resolve_revealed(Space::SheepMarket, &["D144"], &revealed, 5);
    assert_eq!(gain_of(&player, Good::Reed), 1, "round-4 card keeps paying");
}
