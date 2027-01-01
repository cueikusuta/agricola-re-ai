// A094 怠惰な種まき (Lazy Sowman) - per-card definition (Issue #3606).
// Plain line comments only: this file is pulled in via include! inside a
// generated mod block, where inner doc comments fail with E0753.
//
// Identity (data/bga-card-base-ledger.csv row A094 and
// data/bga-card-specs/A094.json, which agree): occupation, no play cost, no
// prerequisite, 0 printed points, post_play = played_area, eligible at 2, 3
// and 4 players. The status/ledger ``implementation_status`` columns are left
// untouched (the ledger batch step owns that flip, D053 precedent).
//
// Printed effect, in my own words (the verbatim transcription stays in the
// ledger card_text column): each time the owner declines an unconditional
// "Sow" action they were given on their own turn, they may immediately place
// one still-unplaced person on any action space of their choice, even an
// occupied one.
//
// Wiring (the D024/D053 played-card-id pattern, no new CardEffect variant):
// ``effects`` stays empty and the engine owns the body by played-card id, so
// nothing about this card can drift from the shared work-phase machinery:
// * ``Game::note_a094_board_declined_sow`` records a board Sow that the owner
//   replaced with a bake (「穀物活用」) or a plow (「耕作」). The printed
//   unconditional Sow is exactly the unrestricted sow those spaces offer.
// * ``Game::execute_granted_action`` records a *declined* granted Sow
//   (``PendingKind::GrantedAction`` with ``detail: None``), which is the
//   card-granted branch of the same predicate.
// * Both feed ``Game::note_a094_declined_sow``, which sets one per-seat stage
//   in ``PublicState::a094_followup_stage`` (`engine.rs` `A094_STAGE_*`). The
//   stage makes the owed follow-up placement the owner's very next turn
//   (``next_worker_or_round`` keeps the seat active, the same shape B024's
//   consecutive placement uses — the printed 「すぐに」 means no other player
//   acts in between) and, for that one turn, opens every action space through
//   ``occupancy_ignore_allowed`` even when another person already occupies it.
//   The official errata that no effect may reuse an *occupied* Meeting Place
//   keeps that single space shut. ``commit_worker_placement`` clears the stage
//   once the follow-up placement lands.
//
// Rulings and sources checked on 2026-12-26 (AGENTS.md #3/#4; my own words,
// no rulebook PDF, card image or card text is added to the repository or the
// PR):
// * Official (primary): the 2016 Revised Edition Lookout Appendix, p.5 —
//   definition of an "unconditional Sow" action (no cap on the number of
//   fields, on the goods per field, or on the crop type), which covers both
//   person-triggered and card-granted sow actions on the owner's turn
//   https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf
// * Official (primary, errata): no card effect may let a second person use an
//   *occupied* Meeting Place. Read from the errata as summarized in the
//   unofficial Compendium v4.1 and recorded in docs/rule-decisions.md, so it
//   is applied here as the Appendix's errata rather than as Compendium text.
// * Designer + publisher statements (unofficial transcription of official
//   answers, so treated as corroboration, not as the sole basis): BoardGameGeek
//   thread 3481489 「How does Lazy Sowman work?」
//   https://boardgamegeek.com/thread/3481489/how-does-lazy-sowman-work
//   (opened 2025-03-19, answers 2025-03-20 by the designer and the publisher):
//   using "Sow and/or bake bread" and only baking *is* declining the Sow, and a
//   Sow the owner cannot perform still counts as declined.
// * Original card text and the occupied-Meeting-Place erratum (unofficial):
//   play-agricola card page id=8074
//   http://play-agricola.com/Agricola/Cards/index.php?id=8074
// * Printed numbers and effect wording cross-check (ja, unofficial, checked
//   2026-11-09 in the spec): BGA Agricola card wiki A094
//   https://agricola.cloudfree.jp/?p=3331
// * Once-per-turn reading (unofficial, deliberately conservative): BoardGameGeek
//   thread 2108049 https://boardgamegeek.com/thread/2108049 disputes chaining
//   repeated declines and leaves the question open, so the engine records at
//   most one follow-up placement per turn instead of guessing. The Compendium's
//   reading that "declining" still means doing something on the space taken
//   keeps "place and do nothing" from counting as a decline.
//
// Known fidelity gaps, recorded here rather than silently approximated:
// * A granted Sow that the engine cannot offer at all (no empty field or no
//   seed, ``handle_grant_action_after_space`` refuses to open the decision)
//   never reaches a decision, so that decline is not recorded even though the
//   ruling above treats the unperformable Sow as declined.
// * Using an occupied *accumulation* space with the follow-up placement pays
//   out whatever the space still holds (usually nothing, because the first
//   user took it). The engine has no per-use "occupied accumulation" payout
//   distinction; the blocking value of the placement is preserved.
// * The follow-up placement may also re-enter a space the owner already
//   occupies, because the printed text says "any action space" and no source
//   checked forbids it; only the occupied Meeting Place is closed.
//
// Registration: build.rs auto-collects this file into
// all_per_card_definitions(); like D024/D053 the id is dropped from the
// verified_band_a_cards() per-card chain (src/cards/band_a.rs) so the default
// deal pools and the protected seeded fixtures keep their composition. The
// engine wiring is live whenever a game's card set carries the definition, and
// the scenario tests below drive it through that ordinary path.
// Test contract: data/bga-card-tests/A094.json
// (A094-normal, A094-not-triggered, A094-boundary, A094-card-granted-sow).

use crate::cards::{CardDefinition, CardKind, PostPlayDestination};

/// Returns the CardDefinition for A094 怠惰な種まき (Lazy Sowman).
///
/// Occupation, no play cost, no prerequisite, 0 printed points. The effect is
/// wired by played-card id in `src/engine.rs` / `src/engine/work.rs` (see the
/// file header), so the definition itself carries no `CardEffect`: the shared
/// work-phase machinery cannot express "decline a Sow" as a card effect, and
/// an empty declaration keeps this card from being a playable no-op only
/// because the engine reads the id directly.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A094".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_e_cards,
        verified_basic_card_set, CardKind, PostPlayDestination,
    };
    use crate::engine::{Action, Detail, Plant};
    use crate::model::{Config, Crop, Game, Improvement, RoundCard, Space, Tile};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    const CARD: &str = "A094";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A094.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A094.json"
    ));

    /// Swap `card` into the revealed round-1 slot while preserving the round
    /// deck partition (`revealed.len() == round`, every card exactly once).
    fn reveal(game: &mut Game, card: RoundCard) {
        if game.public.revealed.contains(&card) {
            return;
        }
        if let Some(pos) = game.hidden_round_deck.iter().position(|&c| c == card) {
            let displaced = game.public.revealed[0];
            game.public.revealed[0] = card;
            game.hidden_round_deck[pos] = displaced;
        }
    }

    fn work(game: &mut Game, space: Space) {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("worker placement applies");
    }

    /// 2-player game where seat 0 owns A094 (plus `extras`) in the played area,
    /// both seats have three persons and `starts_at` begins round 1. The extra
    /// cards are injected the D024/D053 way: the definition joins the set, the
    /// id leaves every card zone and the played area carries it.
    fn a094_game_with(seed: u64, starts_at: usize, extras: &[&str]) -> Game {
        let mut set = verified_basic_card_set(2).expect("verified 2-player set");
        set.definitions.push(card_definition());
        let mut owned = vec![CARD.to_owned()];
        for id in extras {
            let definition = verified_band_e_cards()
                .into_iter()
                .find(|card| card.id == *id)
                .expect("band-E card definition");
            set.definitions.push(definition);
            owned.push((*id).to_owned());
        }
        let config = Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("A094 scenario game setup");
        for hand in &mut game.cards.hands {
            hand.retain(|id| !owned.contains(id));
        }
        game.cards.undealt.retain(|id| !owned.contains(id));
        for player in &mut game.public.players {
            player.family = 3;
        }
        for id in &owned {
            game.public.players[0].played_cards.push(id.clone());
        }
        game.public.start_player = starts_at;
        game.start_round().expect("round 1 start");
        assert_eq!(game.public.work_quota, vec![3, 3]);
        assert_eq!(game.public.active_player, starts_at);
        game
    }

    fn a094_game(seed: u64) -> Game {
        a094_game_with(seed, 0, &[])
    }

    /// A bake-only use of 「穀物活用」 sows nothing, so the space's printed
    /// unconstrained Sow is declined.
    fn bake_only_action() -> Action {
        Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![],
                bake: 1,
            },
        }
    }

    /// Seat 0 can bake bread: it holds the Fireplace and a grain. The market
    /// copy is removed first so the scenario never duplicates an improvement.
    fn prepare_baker(game: &mut Game) {
        game.public
            .improvement_market
            .retain(|improvement| *improvement != Improvement::Fireplace2);
        game.public.players[0]
            .improvements
            .push(Improvement::Fireplace2);
        game.public.players[0].supply.grain = 1;
    }

    #[test]
    fn a094_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        // The body is engine-wired by played-card id (see the file header).
        assert!(definition.effects.is_empty());
    }

    /// Collected exactly once by build.rs. Like D024/D053 the id stays out of
    /// the default registry deal pools: registering it would reshuffle the
    /// seeded deals pinned by the protected integration fixtures. The engine
    /// wiring is live whenever a game's card set carries the definition, which
    /// is how the scenario tests below reach it.
    #[test]
    fn a094_is_collected_once_but_stays_out_of_default_deal_pools() {
        let collected = all_per_card_definitions()
            .iter()
            .filter(|card| card.id == CARD)
            .count();
        assert_eq!(collected, 1);
        for players in 2..=4usize {
            assert!(
                card_set_for_game(players, true).definition(CARD).is_none(),
                "{players}-player default pool keeps its seeded composition"
            );
        }
    }

    #[test]
    fn a094_spec_and_contract_stay_named() {
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A094 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(
            spec["bga"]["eligibility"],
            serde_json::json!({ "2": "yes", "3": "yes", "4": "yes" })
        );
        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("A094 contract is valid JSON");
        let ids: Vec<_> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .filter_map(|case| case["id"].as_str())
            .collect();
        for required in [
            "A094-normal",
            "A094-not-triggered",
            "A094-boundary",
            "A094-card-granted-sow",
        ] {
            assert!(ids.contains(&required), "{required} must stay");
        }
    }

    /// Contract A094-normal plus the printed 「占有されていてもよい」: declining
    /// the board's Sow keeps the turn, reopens the occupied Day Laborer, keeps
    /// an occupied Meeting Place shut, and the follow-up placement spends the
    /// second person on the space another player already occupies.
    #[test]
    fn a094_declined_bake_keeps_the_turn_and_opens_occupied_spaces() {
        let mut game = a094_game_with(4094, 1, &[]);
        reveal(&mut game, RoundCard::GrainUtilization);
        prepare_baker(&mut game);
        // Seat 1 takes the Meeting Place and Day Laborer before seat 0 acts.
        game.commit_worker_placement(1, Space::MeetingPlace);
        work(&mut game, Space::DayLaborer);
        assert_eq!(game.public.active_player, 0);
        assert_eq!(game.public.workers_placed, vec![0, 2]);

        game.apply(bake_only_action())
            .expect("bake-only Grain Utilization applies");
        assert_eq!(game.public.workers_placed, vec![1, 2]);
        assert_eq!(
            game.public.active_player, 0,
            "the follow-up placement is the owner's very next turn"
        );
        assert_eq!(game.public.a094_stage(0), crate::engine::A094_STAGE_PLACING);
        let offered = game.legal_spaces();
        assert!(
            offered.contains(&Space::DayLaborer),
            "the follow-up placement may enter an occupied space"
        );
        assert!(
            !offered.contains(&Space::MeetingPlace),
            "no effect may reuse an occupied Meeting Place"
        );

        let food_before = game.public.players[0].supply.food;
        work(&mut game, Space::DayLaborer);
        assert_eq!(
            game.public.space_occupants.get(&Space::DayLaborer).copied(),
            Some(2),
            "both persons stand on the occupied space"
        );
        assert_eq!(game.public.workers_placed, vec![2, 2]);
        assert_eq!(game.public.players[0].supply.food, food_before + 2);
        assert_eq!(game.public.active_player, 1);
        assert_eq!(game.public.a094_stage(0), crate::engine::A094_STAGE_IDLE);
        game.validate()
            .expect("the follow-up placement leaves a valid state");
    }

    /// Typed baking on 「穀物活用」 is the Web/engine's bake-only route when a
    /// registered oven is owned: it declines the printed unconditional Sow
    /// exactly like `SowDetailed` with empty plantings, so the follow-up
    /// placement is owed and occupied spaces (except Meeting Place) reopen.
    #[test]
    fn a094_typed_baking_declines_the_board_sow() {
        let mut game = a094_game_with(4099, 1, &[]);
        reveal(&mut game, RoundCard::GrainUtilization);
        prepare_baker(&mut game);
        // Seat 1 occupies Meeting Place and Day Laborer before seat 0 acts.
        game.commit_worker_placement(1, Space::MeetingPlace);
        work(&mut game, Space::DayLaborer);
        assert_eq!(game.public.active_player, 0);

        let food_before = game.public.players[0].supply.food;
        let other_supply_before = game.public.players[1].supply.clone();
        let action = Action {
            space: Space::GrainUtilization,
            detail: Detail::BakeWithSources {
                baking: vec![crate::baking_capability::BakingSourceAllocation {
                    source: crate::baking_capability::BakingSource::Major(Improvement::Fireplace2),
                    grain: 1,
                }],
            },
        };
        game.validate_action(&action)
            .expect("typed bake-only Grain Utilization is legal");
        game.apply(action)
            .expect("typed bake-only Grain Utilization applies");
        assert_eq!(game.public.players[0].supply.grain, 0);
        assert_eq!(game.public.players[0].supply.food, food_before + 2);
        assert_eq!(game.public.players[1].supply, other_supply_before);
        assert_eq!(game.public.workers_placed, vec![1, 2]);
        assert_eq!(
            game.public.active_player, 0,
            "the declined typed-bake Sow keeps the owner's turn"
        );
        assert_eq!(game.public.a094_stage(0), crate::engine::A094_STAGE_PLACING);
        let offered = game.legal_spaces();
        assert!(offered.contains(&Space::DayLaborer));
        assert!(!offered.contains(&Space::MeetingPlace));
        assert!(
            game.apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::None,
            })
            .is_err(),
            "an occupied Meeting Place stays shut"
        );

        work(&mut game, Space::DayLaborer);
        assert_eq!(game.public.workers_placed, vec![2, 2]);
        assert_eq!(
            game.public.space_occupants.get(&Space::DayLaborer).copied(),
            Some(2),
            "the follow-up person shares the occupied space"
        );
        assert_eq!(game.public.active_player, 1);
        assert_eq!(game.public.a094_stage(0), crate::engine::A094_STAGE_IDLE);
        game.validate()
            .expect("typed-bake A094 follow-up leaves a valid state");
    }

    /// Contract A094-not-triggered: actually taking the board space's Sow is
    /// not a decline, so the turn passes normally.
    #[test]
    fn a094_sowing_normally_does_not_keep_the_turn() {
        let mut game = a094_game(4095);
        reveal(&mut game, RoundCard::GrainUtilization);
        game.public.players[0].supply.grain = 1;
        game.public.players[0].farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        let planting = Plant {
            cell: 2,
            crop: Crop::Grain,
            extra: false,
        };
        let action = Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![planting],
                bake: 0,
            },
        };
        game.apply(action).expect("the ordinary Sow applies");
        assert_eq!(game.public.workers_placed, vec![1, 0]);
        assert_eq!(game.public.active_player, 1, "a taken Sow never keeps the turn");
        assert_eq!(game.public.a094_stage(0), crate::engine::A094_STAGE_IDLE);
    }

    /// Contract A094-boundary: the owner's last person takes the action, so a
    /// second unplaced person is missing and the decline owes nothing.
    #[test]
    fn a094_requires_a_second_unplaced_person() {
        let mut game = a094_game(4096);
        reveal(&mut game, RoundCard::GrainUtilization);
        prepare_baker(&mut game);
        work(&mut game, Space::Forest);
        work(&mut game, Space::DayLaborer);
        work(&mut game, Space::ClayPit);
        work(&mut game, Space::ReedBank);
        assert_eq!(game.public.active_player, 0);
        assert_eq!(game.public.workers_placed, vec![2, 2]);
        game.apply(bake_only_action())
            .expect("bake-only Grain Utilization applies");
        assert_eq!(game.public.workers_placed, vec![3, 2]);
        assert_eq!(
            game.public.active_player, 1,
            "no follow-up placement is owed without a second person"
        );
        assert_eq!(game.public.a094_stage(0), crate::engine::A094_STAGE_IDLE);
    }

    /// Contract A094-card-granted-sow: a card-granted unconstrained Sow that
    /// the owner declines counts like the board's Sow. E115 種の下僕 grants an
    /// optional Sow after 「野菜の種」, so declining it is the trigger.
    #[test]
    fn a094_declining_a_card_granted_sow_keeps_the_turn() {
        let mut game = a094_game_with(4097, 0, &["E115"]);
        // 「野菜の種」 is a round card, so round 1 must reveal it before the
        // space can be taken (the same swap the Grain Utilization scenarios do).
        reveal(&mut game, RoundCard::VegetableSeeds);
        // E115 only offers the granted Sow when it is performable.
        game.public.players[0].supply.grain = 1;
        game.public.players[0].farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        let action = Action {
            space: Space::VegetableSeeds,
            detail: Detail::None,
        };
        let transition = game
            .apply_with_decisions(action)
            .expect("Vegetable Seeds applies and pauses on E115's grant");
        assert!(matches!(transition, Transition::Paused(_)));
        assert!(matches!(
            game.pending.as_ref().map(|pending| &pending.kind),
            Some(PendingKind::GrantedAction { .. })
        ));
        assert_eq!(
            game.public.a094_stage(0),
            crate::engine::A094_STAGE_IDLE,
            "nothing is declined while the granted Sow is still on offer"
        );

        let decline = PendingResolution::GrantedAction { detail: None };
        assert_eq!(
            game.resolve_pending_and_resume(decline)
                .expect("declining the granted Sow resolves the turn"),
            Transition::Completed
        );
        assert_eq!(
            game.public.workers_placed, vec![1, 0],
            "declining the grant places nobody extra by itself"
        );
        assert_eq!(game.public.active_player, 0, "the declined card-granted Sow keeps the turn");
        assert_eq!(game.public.a094_stage(0), crate::engine::A094_STAGE_PLACING);
    }

    /// The shared recorder keeps one stage per turn and only for the owner of
    /// the card who is the acting player.
    #[test]
    fn a094_declined_sow_recorder_is_idempotent_and_owner_only() {
        let mut game = a094_game(4098);
        // Seat 1 is not the acting player, so nothing is recorded for it.
        game.public.active_player = 1;
        game.note_a094_declined_sow(1);
        assert_eq!(
            game.public.a094_stage(1),
            crate::engine::A094_STAGE_IDLE,
            "seat 1 does not own the card"
        );
        game.public.active_player = 0;
        game.note_a094_declined_sow(0);
        assert_eq!(game.public.a094_stage(0), crate::engine::A094_STAGE_DECLINED);
        game.note_a094_declined_sow(0);
        assert_eq!(game.public.a094_stage(0), crate::engine::A094_STAGE_DECLINED);
    }
}
