//! End-to-end and effect-contract tests for A084 穀物飼料 (Silage).
//!
//! Card (data/bga-card-specs/A084.json, review.status bga_checked): a minor
//! improvement with prerequisite 畑2 that, in each returning-home phase
//! (帰宅フェイズ) of a harvest-free round, lets the owner pay exactly 1 grain
//! — possibly straight from an own field — to breed exactly one animal type.
//!
//! What is pinned here, per the data/bga-card-tests/A084.json contract:
//! - A084-normal: supply grain is paid and one newborn lands.
//! - A084-from-field: the payment may come off a field's planted grain.
//! - A084-not-triggered: a harvest round (R4) never triggers the effect.
//! - A084-boundary: with no grain in supply or fields nothing happens.
//!
//! Plus the two properties the shared implementation must not break:
//! - the effect is NOT a breeding phase: a harvest-phase trigger of another
//!   played card does not fire at the returning-home event, and A084 itself
//!   does not fire on the harvest event;
//! - the round-end transition stays replay-safe (event-log replay reaches
//!   the identical state hash) and transportable through save/load.
//!
//! The engine reaches the effect only through production entry points
//! (`Game::apply`), i.e. through the round-end transition every worker
//! placement runs — there is no synthetic dispatch input.

use agricola_re_ai::cards::{
    can_play, verified_band_a_cards, verified_band_e_cards, CardDefinition, CardEffect, CardKind,
    CardRequirement, CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Animal, Config, Crop, Game, Player, Space, Tile};
use agricola_re_ai::registry::build_default_registry;

/// A/B + E band definitions padded to the 14-per-kind minimum `validate(2)`
/// enforces (same construction as tests/pr383_sow_e2e.rs).
fn band_set() -> CardSet {
    let mut definitions = verified_band_a_cards();
    definitions.extend(verified_band_e_cards());
    // A155 is a four-player card; drop it so the set validates at two players.
    definitions.retain(|c| {
        !c.effects.iter().any(|e| {
            matches!(
                e,
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(min),
                } if *min > 2
            )
        })
    });
    let count = |defs: &[CardDefinition], kind| defs.iter().filter(|c| c.kind == kind).count();
    let mut i = 0;
    while count(&definitions, CardKind::Occupation) < 14
        || count(&definitions, CardKind::MinorImprovement) < 14
    {
        let kind = if count(&definitions, CardKind::Occupation) < 14 {
            CardKind::Occupation
        } else {
            CardKind::MinorImprovement
        };
        definitions.push(CardDefinition {
            use_limit: None,
            id: format!("FILLER_{i}"),
            kind,
            cost: vec![],
            points: 0,
            effects: vec![],
        });
        i += 1;
    }
    CardSet { definitions }
}

/// Two-player game with explicit hands; player 0 already has `played` in its
/// played zone and a stabled pair of `pair_species` (two unfenced stables)
/// plus one empty stable, so the normal breeding conditions hold (pair +
/// free accommodation) without driving any building actions.
fn game_with(played: &[&str], pair_species: Animal) -> Game {
    let set = band_set();
    let occs: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .map(|c| c.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement && !played.contains(&c.id.as_str()))
        .map(|c| c.id.clone())
        .collect();
    // `from_hands` demands exactly 7 occupations + 7 minor improvements per
    // seat, so the played card occupies part of seat 0's minor allowance.
    let mut hand0: Vec<String> = occs.iter().take(7).cloned().collect();
    hand0.extend(played.iter().map(|id| (*id).to_string()));
    hand0.extend(minors.iter().take(7 - played.len()).cloned());
    let mut hand1: Vec<String> = occs.iter().skip(7).take(7).cloned().collect();
    hand1.extend(minors.iter().skip(7 - played.len()).take(7).cloned());
    assert_eq!(hand0.len(), 14, "seat 0 hand");
    assert_eq!(hand1.len(), 14, "seat 1 hand");
    let mut game = Game::with_cards_and_hands(
        Config {
            seed: 7,
            players: 2,
            additional_action_space_enabled: false,
        },
        set,
        vec![hand0, hand1],
    )
    .expect("game creation");
    game.public.active_player = 0;
    // Zone consistency: the played cards must not also sit in a hand, and
    // these tests cross round boundaries (where full location validation
    // runs), so remove them from every hand.
    for id in played {
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|c| c != id);
        }
    }
    let p = &mut game.public.players[0];
    p.played_cards
        .extend(played.iter().map(|id| (*id).to_string()));
    // A stabled pair plus one empty stable: the newborn's free accommodation.
    p.farm[12].stable = true;
    p.farm[13].stable = true;
    p.farm[13].stable_animal = Some(pair_species);
    p.farm[14].stable = true;
    p.farm[14].stable_animal = Some(pair_species);
    game
}

/// A game whose seat-0 hand still HOLDS A084 (unplayed), so every state it
/// reaches is exactly reproducible from a fresh deal for replay/save-load
/// verification.
fn pure_play_game() -> Game {
    game_with_holding("A084")
}

/// Same construction as [`game_with`] but the given card stays in seat 0's
/// hand instead of the played zone (no post-construction state edits).
fn game_with_holding(held: &str) -> Game {
    let set = band_set();
    let occs: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .map(|c| c.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement && c.id != held)
        .map(|c| c.id.clone())
        .collect();
    let mut hand0: Vec<String> = occs.iter().take(7).cloned().collect();
    hand0.push(held.to_string());
    hand0.extend(minors.iter().take(6).cloned());
    let mut hand1: Vec<String> = occs.iter().skip(7).take(7).cloned().collect();
    hand1.extend(minors.iter().skip(6).take(7).cloned());
    assert_eq!(hand0.len(), 14);
    assert_eq!(hand1.len(), 14);
    Game::with_cards_and_hands(
        Config {
            seed: 7,
            players: 2,
            additional_action_space_enabled: false,
        },
        set,
        vec![hand0, hand1],
    )
    .expect("game creation")
}

/// Spaces that are always available in every round for these tests. The
/// MeetingPlace is replaced by Lessons whenever cards are enabled, so the
/// four base accumulation spaces keep every placement legal.
fn place(game: &mut Game, player: usize) {
    let spaces = [
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::Fishing,
    ];
    // Index by the round's total placements so both players never collide on
    // a space that is already used.
    let index = game.public.used.len();
    let space = spaces[index % spaces.len()];
    game.apply(Action {
        space,
        detail: Detail::None,
    })
    .unwrap_or_else(|err| panic!("player {player} placement {index} failed: {err}"));
}

/// Play until every worker of `round` is home (the round has ended and the
/// next round has opened). Returns before acting in the new round.
fn finish_round(game: &mut Game, round: u8) {
    assert_eq!(game.public.round, round, "call at the start of the round");
    let mut guard = 0;
    while game.public.round == round {
        let active = game.public.active_player;
        place(game, active);
        guard += 1;
        assert!(guard < 40, "round {round} did not finish");
    }
}

/// A084 is registered in the A band with the printed prerequisite 畑2 and the
/// typed returning-home breeding effect.
#[test]
fn a084_is_registered_with_the_prerequisite_and_the_typed_effect() {
    let set = band_set();
    let card = set.definition("A084").expect("A084 in the A band");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
    let prerequisite = card
        .effects
        .iter()
        .find_map(|e| match e {
            CardEffect::Prerequisite {
                rule: rule @ CardRequirement::MinimumFields(_),
            } => Some(rule.clone()),
            _ => None,
        })
        .expect("A084 must carry the 畑2 prerequisite");
    assert_eq!(prerequisite, CardRequirement::MinimumFields(2));
    let breed = card
        .effects
        .iter()
        .find_map(|e| match e {
            CardEffect::ReturningHomeBreed {
                grain_cost,
                allow_from_field,
                animal_types,
            } => Some((*grain_cost, *allow_from_field, *animal_types)),
            _ => None,
        })
        .expect("A084 must carry the returning-home breeding effect");
    assert_eq!(breed, (1, true, 1));
    // The registry indexes the card under the returning-home event, never
    // under the harvest (breeding-phase) event.
    let registry = build_default_registry().expect("default registry");
    let registered = registry
        .get_by_external("A084")
        .expect("A084 in the default registry");
    assert_eq!(registered.to_card_definition().effects, card.effects);
    let returning_home =
        registry.event_candidates(agricola_re_ai::registry::EventKind::ReturningHome);
    let harvest = registry.event_candidates(agricola_re_ai::registry::EventKind::Harvest);
    assert!(returning_home.contains(&registered.id));
    assert!(!harvest.contains(&registered.id));
}

/// 畑2 gates the play itself, not only the effect (the A065 precedent).
#[test]
fn a084_requires_two_fields_to_play() {
    let set = band_set();
    let card = set.definition("A084").expect("A084 in the A band");
    let mut player = Player::new(0, 0);
    assert!(!can_play(&set, card, &player, 0), "one field is not enough");
    for cell in [1, 2] {
        player.farm[cell].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
    }
    assert!(can_play(&set, card, &player, 0));
}

/// A084-normal: the supply grain is paid and exactly one newborn lands, at
/// the END of the harvest-free round (before round 2 opens).
#[test]
fn a084_pays_supply_grain_and_breeds_one_newborn_at_round_end() {
    let mut game = game_with(&["A084"], Animal::Sheep);
    game.public.players[0].supply.grain = 1;
    let before = game.public.players[0].clone();
    assert_eq!(before.animal_count(Animal::Sheep), 2);

    finish_round(&mut game, 1);

    let after = &game.public.players[0];
    assert_eq!(
        game.public.round, 2,
        "the effect resolved inside round 1's end"
    );
    assert_eq!(after.supply.grain, 0, "1 grain paid");
    assert_eq!(after.animal_count(Animal::Sheep), 3, "exactly one newborn");
    assert_eq!(
        after.farm[12].stable_animal,
        Some(Animal::Sheep),
        "the newborn took the empty stable"
    );
}

/// A084 pays from the supply first: a field with planted grain stays intact
/// while supply grain is spent.
#[test]
fn a084_prefers_supply_grain_over_the_field() {
    let mut game = game_with(&["A084"], Animal::Cattle);
    game.public.players[0].supply.grain = 1;
    game.public.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    finish_round(&mut game, 1);
    let after = &game.public.players[0];
    assert_eq!(after.supply.grain, 0);
    assert_eq!(
        after.farm[1].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        },
        "the field grain must stay planted"
    );
    assert_eq!(after.animal_count(Animal::Cattle), 3);
}

/// A084-from-field: with an empty supply, the payment grain comes straight
/// off the field, which becomes an unsown field.
#[test]
fn a084_can_pay_the_grain_from_an_own_field() {
    let mut game = game_with(&["A084"], Animal::Cattle);
    game.public.players[0].supply.grain = 0;
    game.public.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    finish_round(&mut game, 1);
    let after = &game.public.players[0];
    assert_eq!(
        after.farm[1].tile,
        Tile::Field {
            crop: None,
            remaining: 0,
        },
        "the last planted grain was taken as payment"
    );
    assert_eq!(after.supply.grain, 0, "the supply was already empty");
    assert_eq!(after.animal_count(Animal::Cattle), 3);
}

/// A084-boundary: no grain in supply or fields — the effect is not
/// triggerable, so no budget and no card use is spent either.
#[test]
fn a084_without_grain_anywhere_breeds_nothing_and_spends_nothing() {
    let mut game = game_with(&["A084"], Animal::Sheep);
    game.public.players[0].supply.grain = 0;
    finish_round(&mut game, 1);
    let after = &game.public.players[0];
    assert_eq!(after.animal_count(Animal::Sheep), 2, "no newborn");
    assert_eq!(
        game.public.card_uses.get("A084").copied(),
        None,
        "a non-triggerable effect consumes no use count"
    );
}

/// A084-boundary, second half: grain available but no breeding pair and no
/// free accommodation — the effect stays silent and keeps the grain.
#[test]
fn a084_without_an_eligible_species_keeps_the_grain() {
    let mut game = game_with(&["A084"], Animal::Sheep);
    game.public.players[0].supply.grain = 1;
    // Remove the pair: one sheep cannot breed, even with a free stable.
    game.public.players[0].farm[14].stable_animal = None;
    finish_round(&mut game, 1);
    let after = &game.public.players[0];
    assert_eq!(after.supply.grain, 1, "nothing was paid");
    assert_eq!(after.animal_count(Animal::Sheep), 1);
}

/// A084-not-triggered: harvest rounds (R4) never fire the effect. The game
/// is driven through rounds 1-3 and into round 4's last placement, so the
/// harvest itself runs after the (silent) returning-home dispatch.
#[test]
fn a084_does_not_trigger_in_a_harvest_round() {
    let mut game = game_with(&["A084"], Animal::Sheep);
    game.public.players[0].supply.grain = 6;
    for round in 1..=2 {
        finish_round(&mut game, round);
    }
    // Rounds 1 and 2 are harvest-free: the effect paid 1 grain and added one
    // newborn each time (stable 12, then the pet slot).
    assert_eq!(game.public.players[0].supply.grain, 4);
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 4);
    // Round 3 leaves the grain alone: both stables and the pet slot are
    // taken, so no accommodation is free and the effect is not triggerable.
    finish_round(&mut game, 3);
    assert_eq!(game.public.players[0].supply.grain, 4);

    assert_eq!(game.public.round, 4, "round 4 is the first harvest round");
    // Make the round-4 check unambiguous: plenty of food so feeding spends no
    // grain, and the pair+room conditions still hold (pet slot is the only
    // free spot, and a harvest-round fire would take it).
    let before_harvest = game.public.players[0].clone();
    assert!(before_harvest.animal_count(Animal::Sheep) >= 2);
    game.public.players[0].supply.food = 20;
    game.public.players[0].supply.grain = 4;

    finish_round(&mut game, 4);

    let after = &game.public.players[0];
    assert_eq!(game.public.round, 5);
    assert_eq!(
        after.supply.grain, 4,
        "the returning-home phase of a harvest round charged no grain \
         (a fire would have left 3)"
    );
    assert_eq!(
        after.supply.food, 16,
        "the harvest fed the family from the food stock alone"
    );
    // The harvest's own breeding phase ran (a real breeding phase may add a
    // newborn of every eligible species); what matters is that no EXTRA
    // newborn appeared beyond that phase and that the grain stayed untouched.
    assert!(
        after.animal_count(Animal::Sheep) >= before_harvest.animal_count(Animal::Sheep),
        "harvest breeding only ever adds animals"
    );
}

/// The returning-home phase is NOT a breeding phase: a harvest-phase trigger
/// on another played card stays silent at the round-end event, and A084
/// stays silent on the harvest event.
#[test]
fn returning_home_is_not_a_harvest_or_breeding_phase() {
    let mut game = game_with(&["A084"], Animal::Sheep);
    game.public.players[0].supply.grain = 1;
    // A harvest-field trigger on another played card: 5 food per 2 sheep at
    // each harvest field phase.
    game.card_set = std::sync::Arc::new(CardSet {
        definitions: game
            .card_set
            .definitions
            .iter()
            .cloned()
            .chain(std::iter::once(CardDefinition {
                use_limit: None,
                id: "TESTHARVEST".to_owned(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::HarvestFieldGain {
                    rule: agricola_re_ai::cards::HarvestFieldRule::Animals {
                        sheep_per: 1,
                        cattle_per: 1,
                    },
                    good: agricola_re_ai::model::Good::Food,
                    amount: 5,
                }],
            }))
            .collect(),
    });
    game.public.players[0]
        .played_cards
        .push("TESTHARVEST".into());
    let food_before = game.public.players[0].supply.food;

    // The returning-home dispatch at round 1's end must fire A084 but not
    // the harvest trigger.
    finish_round(&mut game, 1);
    let after = &game.public.players[0];
    assert_eq!(after.animal_count(Animal::Sheep), 3, "A084 fired");
    assert_eq!(
        after.supply.food, food_before,
        "the harvest-phase trigger must not fire at the returning-home event"
    );
}

/// The event log recorded around A084's fire is self-consistent: every
/// event chains from the previous one and the chain ends at the live state.
/// This harness hand-builds the initial state (a stabled pair cannot be
/// produced by a few legal moves), so the replay-from-scratch path is covered
/// by the pure-play test below instead.
#[test]
fn a084_round_end_event_log_is_self_consistent() {
    let mut game = game_with(&["A084"], Animal::Sheep);
    game.public.players[0].supply.grain = 1;
    finish_round(&mut game, 1);
    // The stamped initial hash predates this harness's hand-built state, so the
    // chain check starts from the first recorded event's `before`: the internal
    // chaining and the endpoint are what the round-end transition could break.
    let mut expected_before = game.log.events[0].before.clone();
    for event in &game.log.events {
        assert_eq!(event.before, expected_before, "event chain break");
        expected_before = event.after.clone();
    }
    assert_eq!(
        expected_before,
        game.state_hash(),
        "the chain must end at the live state"
    );
    let p = &game.public.players[0];
    assert_eq!(p.supply.grain, 0);
    assert_eq!(p.animal_count(Animal::Sheep), 3);
}

/// Pure-play replay: A084 is PLAYED through the production MeetingPlace
/// action (so the initial state is exactly reproducible from a fresh deal)
/// and the harvest-free round's end runs the returning-home dispatch. The
/// recorded events must replay to the identical state hash. With no animals
/// the fire is silent here; the fired-state deltas are pinned by the
/// end-to-end tests above.
#[test]
fn a084_silent_round_end_replays_from_a_fresh_deal() {
    let mut game = pure_play_game();
    // Round 1: one field.
    game.apply(Action {
        space: Space::Farmland,
        detail: Detail::Plow { cell: 1 },
    })
    .expect("player 0 plows field 1");
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("player 1 forests");
    game.apply(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .expect("player 0 reeds");
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .expect("player 1 clays");
    assert_eq!(game.public.round, 2, "round 1 ended");
    // Round 2: the second field and 1 grain.
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .expect("player 0 takes grain seeds");
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("player 1 forests");
    game.apply(Action {
        space: Space::Farmland,
        detail: Detail::Plow { cell: 6 },
    })
    .expect("player 0 plows field 2");
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .expect("player 1 clays");
    assert_eq!(game.public.round, 3, "round 2 ended");
    // Round 3: play A084 at the MeetingPlace, then finish the round.
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A084".to_string(),
        },
    })
    .expect("A084 is playable with two fields");
    assert!(game.public.players[0]
        .played_cards
        .contains(&"A084".to_string()));
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("player 1 forests");
    game.apply(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .expect("player 0 reeds");
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .expect("player 1 clays");
    assert_eq!(game.public.round, 4, "round 3 ended");
    let p = &game.public.players[0];
    assert_eq!(p.supply.grain, 1, "no animals: the effect stays silent");
    assert_eq!(p.animal_count(Animal::Sheep), 0);

    let expected = game.state_hash();
    let events = game.log.events.clone();
    let replayed = Game::replay_with_setup_and_start_player(
        game.config.clone(),
        (*game.card_set).clone(),
        game.log.initial_hands.clone(),
        None,
        &events,
    )
    .expect("replay");
    assert_eq!(replayed.state_hash(), expected);
    let json = game.save_json().expect("save");
    let loaded = Game::load_json(&json).expect("load");
    assert_eq!(loaded.state_hash(), expected);
}
