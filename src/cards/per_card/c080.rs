// C080 岩石地帯 (Rocky Terrain) - per-card definition.
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv `card_text`, the authoritative
// source for this card): each time the owner plows a field - a farmyard field
// tile or a card that provides a field - the owner may additionally buy 1
// stone for 1 food. Cost 1 food, no prerequisite, 0 printed points, played
// area. data/bga-card-specs/C080.json (bga_checked, no unresolved field)
// models it as one optional exchange per field, and
// data/bga-card-tests/C080.json pins the accept / decline / no-food cases.
//
// Ruling evidence: the Agricola Revised Edition Unofficial Compendium v4.1
// (secondary source, English, C080 entry) adds the reading that playing a
// field card counts as plowing a field; this implementation follows it by
// counting newly gained virtual card fields together with new field tiles.
// Sources and dates are recorded in the PR body, not in this file.
//
// Mechanism: the typed vocabulary has no paid field/plow trigger.
// `PassiveRule::OwnFieldGain` (A105 猫車押し) pays nothing and cannot decline,
// and `SpendResourceTrigger` only knows action-space, bake-bread and harvest
// windows, so this definition carries `effects: vec![]` on purpose and the
// engine calls the helpers below (the C053 三つ足やかん / E040 蜂の彫像
// engine-wired shape):
// - `plowed_fields` counts the fields this action added for the owner: new
//   farmyard field tiles plus new virtual card fields
//   (`Player::card_field_count`), i.e. exactly the printed "tile or card"
//   pair. Non-plow field deliveries cannot be separated by a field-count
//   delta; no wired card delivers a field inside a worker action today.
// - `purchase_options` prices the printed purchase: 1 food per stone, one
//   decision option per affordable quantity.
// - `plow_purchase_offer` wraps them in one optional
//   `PendingKind::SpendResource` decision.
// `src/engine/card_hooks.rs` (`apply_post_work_card_effects`, the
// `ChainStep::FinishPlacement` block) offers it at the end of the owner's
// action that plowed, so an action that plows several fields offers one
// stone per field. A card played by that same action cannot answer its own
// trigger (the A105 "not the turn it is played" reading in
// docs/rule-decisions.md).
//
// Recorded coverage limit (not a rule ambiguity): plows that do not run an
// owner work action's post-work chain - the round-start paid plows of A090
// 鋤職人 and D091, and round-space auto deliveries - do not open the purchase
// yet. Extending the offer to those windows needs a plow trigger that can
// pause outside the post-work chain, which stays a separate vocabulary task.
//
// Registration: build.rs auto-collects this file into
// all_per_card_definitions(); verified_band_c_cards() chains it through its
// `starts_with('C')` filter, so the registered pools collect the card exactly
// once.

use crate::cards::{CardDefinition, CardKind, PostPlayDestination, ResolvedSpendOption};
use crate::model::{Good, Player};
use crate::pending::{PendingDecision, PendingKind};

/// External id of this card.
pub(crate) const CARD_ID: &str = "C080";

/// Returns the CardDefinition for C080 岩石地帯 (Rocky Terrain).
///
/// Minor improvement, cost 1 food, no prerequisite, 0 printed points, and the
/// played-area destination. The printed purchase is offered by the
/// engine-wired helper below (see the file header), so the effect vector stays
/// empty by design.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: CARD_ID.to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 1)],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// Fields `player` gained since the pre-action snapshot `previous`.
///
/// A farmyard field tile and a virtual card field both count, matching the
/// printed "field tile or card" wording. Saturating, because a later action
/// may hand a field back (no wired card does, but a negative count must not
/// wrap).
pub(crate) fn plowed_fields(player: &Player, previous: &Player) -> u32 {
    let now = player.farm_fields() + player.card_field_count();
    let before = previous.farm_fields() + previous.card_field_count();
    now.saturating_sub(before) as u32
}

/// One affordable purchase option per stone: `quantity` food for `quantity`
/// stone, up to the fields plowed and the food actually held.
pub(crate) fn purchase_options(fields_plowed: u32, food: u32) -> Vec<ResolvedSpendOption> {
    (1..=fields_plowed.min(food))
        .map(|quantity| ResolvedSpendOption {
            costs: vec![(Good::Food, quantity)],
            gain_goods: vec![(Good::Stone, quantity)],
            gain_animal: None,
            gain_animals: Vec::new(),
            gain_points: 0,
            fence_cost: 0,
        })
        .collect()
}

/// The printed optional 1-food → 1-stone purchase for one action, or `None`
/// when the owner has nothing to buy.
///
/// The card must have been in play before the action (`previous`): the printed
/// window is the plow itself, so a card played by the same action cannot
/// answer it.
pub(crate) fn plow_purchase_offer(player: &Player, previous: &Player) -> Option<PendingDecision> {
    if !previous.played_cards.iter().any(|id| id == CARD_ID) {
        return None;
    }
    let fields = plowed_fields(player, previous);
    let options = purchase_options(fields, player.supply.food);
    if options.is_empty() {
        return None;
    }
    Some(PendingDecision::new(
        0,
        player.id,
        PendingKind::SpendResource {
            source_card: CARD_ID.to_owned(),
            options,
            optional: true,
        },
        String::new(),
        serde_json::json!({
            "card": CARD_ID, "fields_plowed": fields,
            "phase": "After", "card_index": 0, "effect_index": 0,
        }),
    ))
}

/// The scoped C080 Web chain: an actual purchase or the preceding B091
/// Day Laborer plow that can create it. No unrelated plow choices are routed.
pub(crate) fn web_sequence_pending(game: &crate::model::Game, pending: &PendingDecision) -> bool {
    use crate::pending::Continuation;
    let Continuation::PostWork { completion, .. } = &pending.continuation else {
        return false;
    };
    if game.public.players.get(pending.player).is_none()
        || !completion.previous_player.played_cards.iter().any(|id| id == CARD_ID)
    {
        return false;
    }
    match &pending.kind {
        PendingKind::SpendResource { source_card, .. } => {
            source_card == CARD_ID && pending.context["card"] == CARD_ID
        }
        PendingKind::PlowFields { source_card, trigger_space, .. } => {
            source_card == "B091" && *trigger_space == crate::model::Space::DayLaborer
                && completion.action.space == *trigger_space
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{card_definition, plowed_fields, purchase_options, CARD_ID};
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, CardKind, CardSet,
        PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Player, Space, Tile};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C080.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C080.json"
    ));

    fn c080_set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn c080_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD_ID);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Food, 1)]);
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert!(definition.effects.is_empty(), "engine-wired purchase");

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C080 spec JSON");
        assert_eq!(spec["card_id"], CARD_ID);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "food", "amount": 1 }])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["effects"][0]["trigger"], "after_field_gained");
        assert_eq!(spec["effects"][0]["frequency"], "every_use");
        assert_eq!(spec["effects"][0]["optional"], serde_json::json!(true));
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("C080 contract");
        let contract: Vec<&str> = tests["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(contract, spec_ids, "spec ids must match the contract");
        for required in ["C080-normal", "C080-declined", "C080-no-food"] {
            assert!(contract.contains(&required), "{required} is missing");
        }
    }

    #[test]
    fn c080_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD_ID)
                .count(),
            1
        );
    }

    // build.rs collects src/cards/per_card/*.rs into
    // all_per_card_definitions(); verified_band_c_cards() chains the
    // C-prefixed slice into the default registry, so the registered game set
    // must contain C080 at every player count, exactly once.
    #[test]
    fn c080_joins_the_game_card_set_through_band_c() {
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set.definition(CARD_ID).expect("C080 must be dealt");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Food, 1)]);
            assert_eq!(card.points, 0);
            let copies = set
                .definitions
                .iter()
                .filter(|entry| entry.id == CARD_ID)
                .count();
            assert_eq!(copies, 1, "band C chains exactly one C080");
        }
    }

    // ---------------- cost / prerequisite legality ----------------

    /// The printed cost is 1 food and there is no prerequisite: any round is
    /// legal once the food is in stock.
    #[test]
    fn c080_needs_one_food_and_no_prerequisite() {
        let set = c080_set();
        let card = set.definition(CARD_ID).expect("C080 in set");
        let mut rich = Player::new(0, 0);
        rich.supply.set(Good::Food, 1);
        assert!(can_play(&set, card, &rich, 1, 0), "round 1 is legal");
        assert!(can_play(&set, card, &rich, 14, 0), "round 14 is legal");
        let poor = Player::new(0, 0);
        assert!(!can_play(&set, card, &poor, 1, 0), "1 food is required");
    }

    // ---------------- purchase arithmetic ----------------

    #[test]
    fn c080_purchase_options_price_one_food_per_plowed_field() {
        assert!(purchase_options(1, 0).is_empty(), "no food, nothing to buy");
        assert!(purchase_options(0, 3).is_empty(), "no plowed field");
        let one = purchase_options(1, 3);
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].costs, vec![(Good::Food, 1)]);
        assert_eq!(one[0].gain_goods, vec![(Good::Stone, 1)]);
        let three = purchase_options(3, 5);
        assert_eq!(three.len(), 3, "one option per affordable stone");
        assert_eq!(three[2].costs, vec![(Good::Food, 3)]);
        assert_eq!(three[2].gain_goods, vec![(Good::Stone, 3)]);
        let capped = purchase_options(3, 2);
        assert_eq!(capped.len(), 2, "the held food caps the offer");
    }

    #[test]
    fn c080_plowed_fields_counts_new_field_tiles() {
        let previous = Player::new(0, 0);
        let mut after = previous.clone();
        assert_eq!(plowed_fields(&after, &previous), 0);
        after.farm[4].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        assert_eq!(plowed_fields(&after, &previous), 1);
        after.farm[6].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        assert_eq!(plowed_fields(&after, &previous), 2);
    }

    // ---------------- engine scenarios ----------------

    /// A 2-player full-catalog game where seat 0 has played the 1-food C080 at
    /// the Meeting Place and it is seat 0's turn again (the B026 fixture
    /// pattern). Every behaviour test below plays through the production
    /// dispatcher, pause and resume path.
    fn c080_game() -> Game {
        let cards = card_set_for_game(2, true);
        assert!(cards.definition(CARD_ID).is_some());
        let mut occupations: Vec<String> = cards
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation)
            .map(|card| card.id.clone())
            .collect();
        occupations.sort();
        occupations.dedup();
        let mut minors: Vec<String> = cards
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement)
            .filter(|card| card.id != CARD_ID)
            .map(|card| card.id.clone())
            .collect();
        minors.sort();
        minors.dedup();
        // `from_hands` needs seven occupations and seven minors per seat;
        // C080 itself is one of seat 0's seven minors.
        assert!(occupations.len() >= 14 && minors.len() >= 13);
        let mut seat0_hand = vec![CARD_ID.to_string()];
        seat0_hand.extend(occupations.iter().take(7).cloned());
        seat0_hand.extend(minors.iter().take(6).cloned());
        let mut seat1_hand: Vec<String> = occupations.iter().skip(7).take(7).cloned().collect();
        seat1_hand.extend(minors.iter().skip(6).take(7).cloned());
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 9080,
                additional_action_space_enabled: false,
            },
            cards,
            vec![seat0_hand, seat1_hand],
            0,
        )
        .unwrap();
        assert_eq!(game.public.active_player, 0, "seat 0 must start");
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD_ID.to_string(),
            },
        })
        .expect("C080 must be playable at the Meeting Place");
        let played = game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == CARD_ID);
        assert!(played, "C080 entered the played area");
        assert!(!game.has_pending(), "playing C080 raises no decision");
        assert_eq!(game.public.active_player, 1, "seat 1 moves next");
        // Seat 1 takes an inert action so seat 0 becomes the actor again.
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.active_player, 0, "seat 0 acts again");
        game
    }

    /// Contract `C080-normal`: plowing a field offers the purchase and
    /// accepting pays 1 food for 1 stone.
    #[test]
    fn c080_farmland_plow_offers_the_printed_purchase() {
        let mut game = c080_game();
        let food_before = game.public.players[0].supply.food;
        let stone_before = game.public.players[0].supply.stone;
        assert!(food_before >= 1, "the purchase needs one food");

        let transition = game
            .apply_with_decisions(Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 4 },
            })
            .unwrap();
        let pending = match transition {
            Transition::Paused(decision) => decision,
            Transition::Completed => panic!("C080 must offer the purchase"),
        };
        assert_eq!(pending.player, 0, "the offer goes to the owner");
        match &pending.kind {
            PendingKind::SpendResource {
                source_card,
                options,
                optional,
            } => {
                assert_eq!(source_card, CARD_ID);
                assert!(*optional, "the printed purchase is optional");
                assert_eq!(options.len(), 1, "one plowed field, one stone");
                assert_eq!(options[0].costs, vec![(Good::Food, 1)]);
                assert_eq!(options[0].gain_goods, vec![(Good::Stone, 1)]);
            }
            other => panic!("unexpected C080 decision: {other:?}"),
        }
        let stone_now = game.public.players[0].supply.stone;
        assert_eq!(stone_now, stone_before, "nothing before the answer");

        let answer = PendingResolution::SpendResource {
            option_index: Some(0),
        };
        let done = game.resolve_pending_and_resume(answer).unwrap();
        assert_eq!(done, Transition::Completed);
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.food, food_before - 1);
        assert_eq!(owner.supply.stone, stone_before + 1);
        let plowed = matches!(owner.farm[4].tile, Tile::Field { crop: None, .. });
        assert!(plowed, "the Farmland plow resolved");
        assert!(!game.has_pending(), "the action completed");
    }

    /// Contract `C080-declined`: the printed "may" can be refused, which
    /// changes nothing.
    #[test]
    fn c080_declined_purchase_changes_nothing() {
        let mut game = c080_game();
        let food_before = game.public.players[0].supply.food;
        let stone_before = game.public.players[0].supply.stone;

        let transition = game
            .apply_with_decisions(Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 4 },
            })
            .unwrap();
        assert!(matches!(transition, Transition::Paused(_)));
        let answer = PendingResolution::SpendResource { option_index: None };
        let done = game.resolve_pending_and_resume(answer).unwrap();
        assert_eq!(done, Transition::Completed);
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.food, food_before, "no food is paid");
        assert_eq!(owner.supply.stone, stone_before, "no stone is gained");
        let plowed = matches!(owner.farm[4].tile, Tile::Field { crop: None, .. });
        assert!(plowed, "the plow itself still resolved");
    }

    /// Contract `C080-no-food`: without food the purchase cannot be paid, so
    /// no decision opens and the plow still resolves.
    #[test]
    fn c080_without_food_offers_nothing() {
        let mut game = c080_game();
        game.public.players[0].supply.food = 0;
        let stone_before = game.public.players[0].supply.stone;

        let done = game
            .apply_with_decisions(Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 4 },
            })
            .unwrap();
        assert_eq!(done, Transition::Completed, "nothing can be paid");
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.stone, stone_before);
        assert_eq!(owner.supply.food, 0);
        let plowed = matches!(owner.farm[4].tile, Tile::Field { crop: None, .. });
        assert!(plowed);
    }

    /// The trigger is the plow, not the turn: an action that gains no field
    /// offers nothing.
    #[test]
    fn c080_action_without_a_plow_offers_nothing() {
        let mut game = c080_game();
        let stone_before = game.public.players[0].supply.stone;
        let done = game
            .apply_with_decisions(Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            })
            .unwrap();
        assert_eq!(done, Transition::Completed, "no field was plowed");
        assert_eq!(game.public.players[0].supply.stone, stone_before);
    }

    #[test]
    fn c080_after_b091_optional_plow_offers_once_and_replays() {
        let mut set = card_set_for_game(2,true);
        let named=["B091","C080"];
        set.definitions.sort_by_key(|card| !named.contains(&card.id.as_str()));
        let mut hands=vec![Vec::new();2];
        for kind in [CardKind::Occupation,CardKind::MinorImprovement] {
            let mut definitions=set.definitions.iter().filter(|card|card.kind==kind);
            for hand in &mut hands {
                hand.extend(definitions.by_ref().take(7).map(|card|card.id.clone()));
            }
        }
        let mut game=Game::with_cards_and_hands_with_start_player(
            Config {players:2,seed:3600,additional_action_space_enabled:false},
            set,hands,0).unwrap();
        for (space,detail) in [
            (Space::Lessons,Detail::PlayOccupation {card_id:"B091".into()}),
            (Space::Fishing,Detail::None),
            (Space::MeetingPlace,Detail::PlayMinor {card_id:"C080".into()}),
            (Space::Forest,Detail::None),
        ] {
            game.apply(Action {space,detail}).unwrap();
        }
        assert_eq!(game.public.round,2);
        let step=game.apply_with_decisions(Action {space:Space::DayLaborer,detail:Detail::None}).unwrap();
        assert!(matches!(&step,Transition::Paused(p)
            if matches!(&p.kind,PendingKind::PlowFields {source_card,..} if source_card=="B091")));
        let original=game.save_json().unwrap();
        let mut decline=Game::load_json(&original).unwrap();
        assert!(matches!(decline.resolve_pending_and_resume(PendingResolution::PlowFields {
            site_indices:vec![]
        }).unwrap(),Transition::Completed));
        assert_eq!(decline.public.players[0].farm_fields(),0);
        let step=game.resolve_pending_and_resume(PendingResolution::PlowFields {
            site_indices:vec![0]
        }).unwrap();
        assert!(matches!(&step,Transition::Paused(p)
            if matches!(&p.kind,PendingKind::SpendResource {source_card,..} if source_card=="C080")));
        assert_eq!(game.public.players[0].farm_fields(),1);
        assert_eq!(game.public.workers_placed[0],1);
        let food=game.public.players[0].supply.food;
        let stone=game.public.players[0].supply.stone;
        let saved=game.save_json().unwrap();
        let mut forged=game.clone();
        forged.pending_mut().unwrap().context["fields_plowed"]=serde_json::json!(2);
        assert!(Game::load_json(&forged.save_json().unwrap()).is_err());
        for accepted in [false,true] {
            let mut restored=Game::load_json(&saved).unwrap();
            assert!(matches!(restored.resolve_pending_and_resume(PendingResolution::SpendResource {
                option_index: if accepted {Some(0)} else {None}
            }).unwrap(),Transition::Completed));
            assert_eq!(restored.public.players[0].farm_fields(),1);
            assert_eq!(restored.public.workers_placed[0],1);
            assert_eq!(restored.public.players[0].supply.food,food-u32::from(accepted));
            assert_eq!(restored.public.players[0].supply.stone,stone+u32::from(accepted));
            assert_eq!(Game::load_json(&restored.save_json().unwrap()).unwrap().public,restored.public);
        }
    }

}
