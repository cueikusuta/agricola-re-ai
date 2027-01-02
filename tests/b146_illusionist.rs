//! B146 イリュージョニスト (Illusionist): each time the owner uses a
//! building-resource accumulation space, discarding one hand card gives one
//! more of the good that accumulates there (Issue #2299).
//!
//! The game cases play the card through Lessons and use real spaces. The table
//! cases drive the after-worker dispatcher directly, to cover every space of
//! the set and an owner who is not seat 0. Hand order and declining are left
//! to Issue #2254.

use agricola_re_ai::card_events::{
    apply_after_worker_optional_decision_with_board, dispatch_after_worker_with_previous,
    resolve_discard_for_building_resource, DispatchContext, PhaseTriggerData,
};
use agricola_re_ai::cards::{
    building_resource_accumulation_spaces, card_set_for_game, verified_band_b_cards, CardEffect,
    CardKind, CardRequirement, CardSet, CardState, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Player, Space};
use agricola_re_ai::pending::{PendingKind, Transition};
use agricola_re_ai::registry::EventKind;
use std::collections::{BTreeMap, BTreeSet};

const CARD: &str = "B146";
/// The owner's seat at the table; seats 0 and 2 hold cards too.
const OWNER: usize = 1;

fn ids(cards: &[&str]) -> Vec<String> {
    cards.iter().copied().map(str::to_owned).collect()
}

/// Three seats with B146 in play at `OWNER`.
struct Table {
    set: CardSet,
    players: Vec<Player>,
    cards: CardState,
    /// The engine's per-card count of effects that triggered.
    uses: BTreeMap<String, u32>,
}

impl Table {
    fn new() -> Self {
        let mut players: Vec<Player> = (0..3).map(|seat| Player::new(seat, 0)).collect();
        players[OWNER].played_cards.push(CARD.to_owned());
        Self {
            set: CardSet {
                definitions: verified_band_b_cards(),
            },
            players,
            cards: CardState {
                hands: vec![ids(&["B122"]), ids(&["B142", "B144"]), ids(&["B147"])],
                undealt: ids(&["B153"]),
                ..CardState::default()
            },
            uses: BTreeMap::new(),
        }
    }

    /// Finish a use of `space` whose core action has already moved `taken`
    /// goods into the supply and emptied the space.
    fn use_space(&mut self, seat: usize, space: Space, taken: u32) {
        if let Some((good, _)) = space.accumulation() {
            self.players[seat].supply.gain(good, taken);
        }
        let mut piles = BTreeMap::new();
        let transition = dispatch_after_worker_with_previous(
            &self.set,
            seat,
            space,
            None,
            &mut self.cards,
            &mut self.players,
            &mut Vec::new(),
            &mut BTreeMap::new(),
            5,
            0,
            &BTreeSet::new(),
            &mut piles,
            &BTreeMap::new(),
            &mut 100,
            &mut self.uses,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut None,
            true,
            &mut BTreeMap::new(),
            None,
            Some(&BTreeMap::from([(space, taken)])),
            None,
            1,
            Vec::new(),
        )
        .unwrap();
        match transition {
            Transition::Completed => {}
            Transition::Paused(pending) => {
                assert!(matches!(
                    &pending.kind,
                    PendingKind::Custom { source_card, payload }
                        if source_card == "B146"
                            && payload["action"] == "discard_for_building_resource"
                ));
                let mut delayed = BTreeMap::new();
                let mut schedule = BTreeMap::new();
                apply_after_worker_optional_decision_with_board(
                    &pending,
                    &mut self.players[OWNER],
                    &mut delayed,
                    &mut schedule,
                    None,
                    None,
                    None,
                    Some(&mut self.cards),
                    Some(&self.set),
                    None,
                    3,
                    5,
                    true,
                    &serde_json::json!({}),
                )
                .unwrap();
            }
        }
        assert!(piles.is_empty(), "the emptied space is left alone");
    }
}

/// Whether the engine counted a B146 trigger after a space use.
fn triggered(uses: &BTreeMap<String, u32>) -> bool {
    uses.contains_key("B146:WorkerPlaced")
}

fn place(game: &mut Game, space: Space) {
    game.apply(Action {
        space,
        detail: Detail::None,
    })
    .unwrap();
}

/// Round 1 of a three-player game: seat 0 played B146 with its first worker
/// and is about to place its second.
fn game_after_playing_b146() -> Game {
    let set = card_set_for_game(3, true);
    let mut hands = vec![Vec::new(); 3];
    hands[0].push(CARD.to_owned());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != CARD);
        for (seat, hand) in hands.iter_mut().enumerate() {
            let held = usize::from(seat == 0 && kind == CardKind::Occupation);
            hand.extend(deck.by_ref().take(7 - held).map(|card| card.id.clone()));
        }
    }
    let config = Config {
        players: 3,
        seed: 2,
        ..Config::default()
    };
    let mut game = Game::with_cards_and_hands_with_start_player(config, set, hands, 0).unwrap();
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: CARD.to_owned(),
        },
    })
    .unwrap();
    place(&mut game, Space::DayLaborer);
    place(&mut game, Space::Fishing);
    assert_eq!(game.public.active_player, 0);
    game
}

#[test]
fn b146_definition_matches_the_card_record() {
    let cards = verified_band_b_cards();
    let card = cards.iter().find(|card| card.id == CARD).unwrap();
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(
        card.effects,
        [
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            },
            CardEffect::AfterWorkerOptionalDiscardForBuildingResource { amount: 1 },
        ]
    );
    for (players, dealt) in [(2, false), (3, true), (4, true)] {
        let set = card_set_for_game(players, true);
        assert_eq!(set.definition(CARD).is_some(), dealt, "{players} players");
    }
}

#[test]
fn b146_discards_one_hand_card_to_add_one_accumulated_good() {
    for space in building_resource_accumulation_spaces() {
        let (good, _) = space.accumulation().unwrap();
        let mut table = Table::new();
        table.use_space(OWNER, space, 3);
        let supply = &table.players[OWNER].supply;
        assert_eq!(supply.get(good), 4, "{space:?}: its 3 and 1 more");
        assert_eq!(supply.building_total(), 4, "{space:?}: no other good");
        assert_eq!(table.cards.hands[OWNER], ["B144"], "{space:?}: one card");
    }
}

/// The contract case B146-normal in a real game: in round 1 the Clay Pit holds
/// 1 clay.
#[test]
fn b146_use_in_a_real_game_is_saved_and_replayed() {
    let mut game = game_after_playing_b146();
    let before = game.cards.clone();
    place(&mut game, Space::ClayPit);
    assert!(triggered(&game.public.card_uses));
    assert_eq!(game.public.players[0].supply.clay, 2);
    assert_eq!(game.cards.discarded_for(0), &before.hands[0][..1]);
    assert_eq!(game.cards.hands[0], before.hands[0][1..]);
    assert_eq!(game.cards.hands[1..], before.hands[1..]);
    assert_eq!(game.cards.undealt, before.undealt);
    game.validate().unwrap();

    let restored = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_eq!(restored.cards, game.cards);
    assert_eq!(restored.state_hash(), game.state_hash());
    let replayed = Game::replay_with_setup_and_start_player(
        game.config.clone(),
        (*game.card_set).clone(),
        game.log.initial_hands.clone(),
        game.log.initial_start_player_override,
        &game.log.events,
    )
    .unwrap();
    assert_eq!(replayed.cards, game.cards);
    assert_eq!(replayed.state_hash(), game.state_hash());
}

#[test]
fn b146_no_trigger_when_hand_is_empty() {
    let mut game = game_after_playing_b146();
    // Return the hand to the deck, so every card still has one location.
    let hand = std::mem::take(&mut game.cards.hands[0]);
    game.cards.undealt.extend(hand);
    let before = game.cards.clone();
    place(&mut game, Space::Forest);
    assert!(game.public.used.contains(&Space::Forest));
    assert_eq!(game.public.players[0].supply.wood, 3, "the use still pays");
    assert!(!triggered(&game.public.card_uses));
    assert_eq!(game.cards, before);
    game.validate().unwrap();
}

#[test]
fn b146_discard_source_is_hand_not_deck() {
    let mut table = Table::new();
    table.use_space(OWNER, Space::ReedBank, 1);
    assert_eq!(table.cards.discarded_for(OWNER), ["B142"]);
    assert_eq!(table.cards.discarded.len(), 1, "nobody else discards");
    assert_eq!(table.cards.hands, [["B122"], ["B144"], ["B147"]]);
    assert_eq!(table.cards.undealt, ["B153"], "the deck stays whole");
    for (seat, player) in table.players.iter().enumerate() {
        assert_eq!(player.id, seat);
        assert_eq!(player.has_discarded_from_hand, seat == OWNER);
    }
}

#[test]
fn b146_needs_the_owners_use_of_a_building_resource_space() {
    let mut table = Table::new();
    let before = table.cards.clone();
    for seat in [0, 2] {
        table.use_space(seat, Space::Forest, 3);
    }
    for space in [
        Space::Fishing,
        Space::TravelingPlayers,
        Space::SheepMarket,
        Space::ResourceMarket,
        Space::DayLaborer,
    ] {
        table.use_space(OWNER, space, 2);
    }
    assert!(!triggered(&table.uses));
    assert_eq!(table.cards, before);
    assert_eq!(table.players[OWNER].supply.building_total(), 0);
}

/// C035 ランタンの家 forbids discarding, so the owner has nothing to pay with.
#[test]
fn b146_no_trigger_when_discarding_is_forbidden() {
    let mut table = Table::new();
    let before = table.cards.clone();
    table.players[OWNER].prohibit_hand_discard = true;
    table.use_space(OWNER, Space::Forest, 3);
    assert!(!triggered(&table.uses));
    assert_eq!(table.cards, before);
    assert_eq!(table.players[OWNER].supply.wood, 3);
}

/// The dispatcher passes the default decision; any other one fits the same
/// place. This one pays with the last card.
#[test]
fn b146_decision_is_replaceable() {
    let mut table = Table::new();
    let trigger = PhaseTriggerData {
        space: Some(Space::WesternQuarry),
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: BTreeSet::new(),
        site: EventKind::WorkerPlaced,
        event_kind: EventKind::WorkerPlaced,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
        worker_gain: None,
        all_accumulated_animals_accommodated: false,
        worker_is_last: false,
        d074_wood_paid: 0,
        d074_qualifying: false,
    };
    let mut ctx = DispatchContext {
        card_set: &table.set,
        player: &mut table.players[OWNER],
        card_accumulations: &mut BTreeMap::new(),
        cards: &mut table.cards,
        improvement_market: &mut Vec::new(),
        delayed_well: &mut BTreeMap::new(),
        round: 5,
        start_player: 0,
        used_spaces: &BTreeSet::new(),
        accumulations: None,
        well_food_schedule: None,
        animal_accumulations: None,
        event_budget: &mut 100,
        card_uses: &mut table.uses,
        card_uses_game: &mut BTreeMap::new(),
        card_use_limits: &BTreeMap::new(),
        pending: &mut None,
        actor: OWNER,
        card_owner: OWNER,
        beneficiary: OWNER,
        pause_permitted: false,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 1,
        animal_accumulations_mut: None,
        space_extra_goods: None,
        card_stacks: None,
        player_count: 3,
    };
    let last = |hand: &[String]| hand.last().cloned();
    resolve_discard_for_building_resource(&mut ctx, 1, &trigger, last).unwrap();
    assert_eq!(table.cards.discarded_for(OWNER), ["B144"]);
    assert_eq!(table.cards.hands[OWNER], ["B142"]);
    assert_eq!(table.players[OWNER].supply.stone, 1);
}
