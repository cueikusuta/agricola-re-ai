// D097 無心する学生 (Begging Student) - per-card definition (Issue #3253).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};

/// Returns the CardDefinition for D097 無心する学生 (Begging Student).
///
/// Occupation, no individual cost, no prerequisite, no printed points
/// (ledger `data/bga-card-base-ledger.csv` row D097, the source of truth).
/// Printed effect (ledger `card_text`): 「このカードを出したとき、すぐに物乞い1を
/// 得る。収穫のはじめに職業コストを支払うことなく職業1を出してもよい。」
///
/// Two effects:
/// 1. On play, the owner immediately takes 1 begging marker (-3 points at
///    end-of-game scoring, Official Rules p.11 — NOT 1 food; Compendium
///    v4.1 and PlayAgricola id=6664 agree, see the spec references). The
///    marker is applied by both on-play projections
///    (`apply_on_play_with_receipts` and the dispatcher Before-phase
///    handler `handle_on_play_gain_begging`).
/// 2. At the start of EACH harvest (畑フェイズ前), the owner MAY play one
///    occupation from hand without paying the occupation cost (once per
///    harvest). `returning_home::harvest_start_free_occupation_effects`
///    schedules the offer in the AfterReturningHome window, restricted to
///    `HARVEST_ROUNDS`; it rides the shared
///    `ReturningHomeOp::NightSchoolOccupation` op at fee 0 (B028/D028
///    precedent: the headless path declines, and accepting runs the
///    canonical `play_occupation_with_fee(..., 0, ...)` helper, so the play
///    still counts as an occupation played).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D097".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayGainBegging { amount: 1 },
            CardEffect::HarvestStartFreeOccupation,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        card_set_for_game, CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Space};
    use crate::pending::{PendingResolution, Transition};
    use crate::returning_home::is_d097_free_occupation_offer;

    const CARD: &str = "D097";
    /// The zero-cost, effect-free occupation the free-play offer targets.
    const SCEN_OCC: &str = "D097_SCEN_OCC";

    fn definition_for(id: &str) -> CardDefinition {
        if id == CARD {
            card_definition()
        } else if id.starts_with("D097_SCEN_OCC") {
            // Zero printed cost and no effects keep the accepted play's
            // ledger exact: the only food movement is the waived fee.
            CardDefinition {
                use_limit: None,
                id: id.to_owned(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            }
        } else {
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
    }

    /// A 2-player game on a synthetic set (D097 + inert scenario cards), so
    /// every food movement below is attributable to D097 itself. With
    /// `hand_occupation` the owner keeps one playable occupation after the
    /// D097 play; without one the harvest-start offer has nothing to offer.
    /// The set always defines 15 occupations so `CardSet::validate` holds
    /// (seven of each kind per player); the unused ones stay undealt.
    fn scenario_game(hand_occupation: bool) -> Game {
        let mut hands = vec![Vec::new(); 2];
        hands[0].push(CARD.to_owned());
        if hand_occupation {
            hands[0].push(SCEN_OCC.to_owned());
            for offset in 2..7 {
                hands[0].push(format!("D097_SCEN_OCC_F{offset}"));
            }
        } else {
            for offset in 0..13 {
                hands[0].push(format!("D097_SCEN_MIN_0_{offset}"));
            }
        }
        if hand_occupation {
            for offset in 0..7 {
                hands[0].push(format!("D097_SCEN_MIN_0_{offset}"));
            }
        }
        for offset in 0..7 {
            hands[1].push(format!("D097_SCEN_OCC_1_{offset}"));
        }
        for offset in 0..7 {
            hands[1].push(format!("D097_SCEN_MIN_1_{offset}"));
        }
        let mut definitions = vec![definition_for(CARD), definition_for(SCEN_OCC)];
        for offset in 2..=7 {
            definitions.push(definition_for(&format!("D097_SCEN_OCC_F{offset}")));
        }
        for offset in 0..7 {
            definitions.push(definition_for(&format!("D097_SCEN_OCC_1_{offset}")));
        }
        for offset in 0..13 {
            definitions.push(definition_for(&format!("D097_SCEN_MIN_0_{offset}")));
        }
        for offset in 0..7 {
            definitions.push(definition_for(&format!("D097_SCEN_MIN_1_{offset}")));
        }
        let set = CardSet { definitions };
        set.validate(2).expect("D097 scenario set validates");
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 97,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("game setup")
    }

    /// The real deal pool, for the registration and projection contracts.
    fn pool_set() -> crate::cards::CardSet {
        card_set_for_game(2, true)
    }

    fn work(game: &mut Game, space: Space, detail: Detail) {
        game.apply_with_decisions(Action { space, detail })
            .unwrap_or_else(|err| panic!("{space:?}: {err}"));
    }

    /// Seat-aware neutral filler that never touches the Lessons spaces, so
    /// the tests keep full control over occupation plays. `headless` uses
    /// `Game::apply` (no decision channel) instead of the answering apply.
    fn fill_one(game: &mut Game, headless: bool) {
        let seat = game.public.active_player;
        let legal = game.legal_spaces();
        let preferred: &[Space] = if seat == 0 {
            &[Space::DayLaborer, Space::Fishing, Space::GrainSeeds]
        } else {
            &[
                Space::ClayPit,
                Space::ReedBank,
                Space::DayLaborer,
                Space::Fishing,
                Space::GrainSeeds,
            ]
        };
        let space = preferred
            .iter()
            .copied()
            .find(|space| legal.contains(space))
            .expect("neutral filler space");
        let action = Action {
            space,
            detail: Detail::None,
        };
        if headless {
            game.apply(action)
                .unwrap_or_else(|err| panic!("{space:?}: {err}"));
        } else {
            work(game, space, Detail::None);
        }
    }

    /// Places workers until a decision pauses the game (`true`) or the
    /// round advances past `target_round` without one (`false`). The last
    /// placement of a round runs the returning-home stages, so a harvest-
    /// round offer surfaces while `round` still shows the harvest round.
    fn fill_until(game: &mut Game, target_round: u8, headless: bool) -> bool {
        let mut moves = 0;
        while game.public.round <= target_round {
            if game.has_pending() {
                return true;
            }
            moves += 1;
            assert!(moves < 400, "filler loop did not converge");
            fill_one(game, headless);
        }
        false
    }

    /// Plays D097 as seat 0's FIRST occupation in round 1 (the Lessons fee
    /// is 0 before any occupation is played, and the start player opens with
    /// 2 food), so the food supply is untouched by the play.
    fn play_d097(game: &mut Game) {
        assert_eq!(game.public.round, 1);
        assert_eq!(game.public.active_player, 0, "seat 0 acts first");
        let food_before = game.public.players[0].supply.get(Good::Food);
        work(
            game,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: CARD.to_owned(),
            },
        );
        assert_eq!(game.public.players[0].begging, 1, "on-play begging marker");
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_before,
            "the marker is begging, not food, and the first play is free"
        );
    }

    /// Reaches the round-4 D097 offer. The owner lives off the Day-Laborer
    /// and Fishing fills, so the harvest feeding never takes a begging
    /// marker and the begging assertions stay exact without out-of-band
    /// state edits (those would break the replay hash checks).
    fn at_first_harvest_offer() -> Game {
        let mut game = scenario_game(true);
        play_d097(&mut game);
        assert!(
            fill_until(&mut game, 4, false),
            "round 4 (the first harvest) must pause at the D097 offer"
        );
        let pending = game.pending().expect("the D097 offer is stored");
        assert!(is_d097_free_occupation_offer(pending));
        assert_eq!(pending.player, 0);
        game
    }

    /// The first hand-occupation choice in the pending offer's payload.
    fn first_choice_card(game: &Game) -> String {
        let pending = game.pending().expect("pending offer");
        let choices = pending.context["effect"]["op"]["choices"]
            .as_array()
            .expect("offer choices")
            .clone();
        assert!(!choices.is_empty(), "an occupation choice is offered");
        choices[0]["card_id"]
            .as_str()
            .expect("choice card id")
            .to_owned()
    }

    fn choose(index: usize) -> PendingResolution {
        PendingResolution::Custom {
            payload: serde_json::json!({ "action": "choose_option", "index": index }),
        }
    }

    fn decline() -> PendingResolution {
        PendingResolution::Custom {
            payload: serde_json::json!({ "action": "decline" }),
        }
    }

    fn assert_replays(game: &Game) {
        let loaded = Game::load_json(&game.save_json().expect("save")).expect("load");
        assert_eq!(loaded.state_hash(), game.state_hash());
        assert_eq!(loaded.pending(), game.pending());
    }

    fn occupations_in_play(game: &Game) -> usize {
        game.public.players[0]
            .played_cards
            .iter()
            .filter(|id| {
                game.card_set
                    .definition(id)
                    .is_some_and(|card| card.kind == CardKind::Occupation)
            })
            .count()
    }

    #[test]
    fn d097_definition_matches_the_ledger_and_joins_every_player_count() {
        let card = card_definition();
        assert_eq!(card.id, CARD);
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty(), "no individual cost");
        assert_eq!(card.points, 0);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            card.effects,
            vec![
                CardEffect::OnPlayGainBegging { amount: 1 },
                CardEffect::HarvestStartFreeOccupation,
            ]
        );
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let found = set.definition(CARD).expect("D097 joins the pool");
            assert_eq!(found.effects, card.effects);
            assert_eq!(found.cost, card.cost);
        }
    }

    #[test]
    fn d097_playing_takes_one_begging_marker_not_food() {
        let mut game = scenario_game(true);
        play_d097(&mut game);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == CARD));
        assert_replays(&game);
    }

    #[test]
    fn d097_on_play_projection_and_legacy_projection_agree() {
        let set = pool_set();
        let mut player = crate::model::Player::new(0, 0);
        crate::cards::apply_on_play_effects_at_round(&set, &mut player, CARD, Some(1))
            .expect("on-play projection");
        assert_eq!(player.begging, 1);
        assert_eq!(player.supply.get(Good::Food), 0, "no food substitute");
    }

    #[test]
    fn d097_harvest_start_offer_plays_an_occupation_free() {
        let mut game = at_first_harvest_offer();
        assert_eq!(first_choice_card(&game), SCEN_OCC);
        // A declined twin feeds identically, so any food difference between
        // the two isolates the accepted play itself.
        let mut twin = game.clone();
        let hand_before = game.cards.hands[0].len();
        let played_before = game.public.players[0].played_cards.len();
        let occupations_before = occupations_in_play(&game);
        let begging_before = game.public.players[0].begging;

        let step = game
            .resolve_pending_and_resume(choose(0))
            .expect("accept the free occupation play");
        twin.resolve_pending_and_resume(decline())
            .expect("decline the twin's offer");
        assert_eq!(step, Transition::Completed);
        assert_eq!(game.public.round, 5, "the harvest ran after the offer");
        assert_eq!(twin.public.round, 5);
        assert_eq!(game.cards.hands[0].len(), hand_before - 1);
        assert_eq!(game.public.players[0].played_cards.len(), played_before + 1);
        assert_eq!(occupations_in_play(&game), occupations_before + 1);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == SCEN_OCC));
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            twin.public.players[0].supply.get(Good::Food),
            "the occupation cost is waived: only the shared feeding moved food"
        );
        assert_eq!(game.public.players[0].begging, begging_before);
        assert_replays(&game);
        assert_replays(&twin);
    }

    #[test]
    fn d097_declined_offer_keeps_the_hand_and_advances() {
        let mut game = at_first_harvest_offer();
        let hand_before = game.cards.hands[0].len();
        let played_before = game.public.players[0].played_cards.len();
        game.resolve_pending_and_resume(decline())
            .expect("decline the offer");
        assert_eq!(game.public.round, 5, "the harvest ran anyway");
        assert_eq!(game.cards.hands[0].len(), hand_before);
        assert_eq!(game.public.players[0].played_cards.len(), played_before);
        assert_replays(&game);
    }

    #[test]
    fn d097_headless_harvest_declines_and_replays() {
        let mut game = scenario_game(true);
        play_d097(&mut game);
        assert!(
            !fill_until(&mut game, 4, true),
            "the headless path never offers"
        );
        assert!(!game.has_pending(), "the headless path never offers");
        assert_eq!(game.public.round, 5);
        assert_eq!(game.public.players[0].begging, 1);
        assert_eq!(game.cards.hands[0].len(), 13, "the hand is untouched");
        assert_replays(&game);
    }

    #[test]
    fn d097_no_occupation_in_hand_never_offers() {
        let mut game = scenario_game(true);
        play_d097(&mut game);
        // Empty the owner's hand of occupations. The setup requires seven
        // dealt occupations per seat, so the fillers move to the undealt
        // pool here (b028's remove_seat0_occupations shape); the swap is an
        // out-of-band edit, so this negative-path test skips the replay
        // check the other tests carry.
        let removed: Vec<String> = game.cards.hands[0]
            .iter()
            .filter(|id| {
                game.card_set
                    .definition(id)
                    .is_some_and(|card| card.kind == CardKind::Occupation)
            })
            .cloned()
            .collect();
        game.cards.hands[0].retain(|id| !removed.contains(id));
        for id in &removed {
            if !game.cards.undealt.contains(id) {
                game.cards.undealt.push(id.clone());
            }
        }
        assert!(
            !fill_until(&mut game, 5, false),
            "no pause without a hand occupation"
        );
        assert!(!game.has_pending());
        assert_eq!(
            game.public.round, 6,
            "rounds 5 (and the loop boundary past 5) pass without an offer"
        );
    }

    #[test]
    fn d097_offer_reopens_at_the_next_harvest_once_per_harvest() {
        let mut game = at_first_harvest_offer();
        game.resolve_pending_and_resume(decline())
            .expect("decline the round-4 offer");
        // Rounds 5 and 6 are not harvest rounds: the offer must stay closed.
        assert!(
            !fill_until(&mut game, 6, false),
            "no offer outside harvest rounds"
        );
        assert!(!game.has_pending(), "round 6 is not a harvest round");
        // Round 7 is the next harvest: the offer returns.
        assert!(
            fill_until(&mut game, 7, false),
            "the next harvest offers the free occupation again"
        );
        let pending = game.pending().expect("the round-7 offer");
        assert!(is_d097_free_occupation_offer(pending));
        game.resolve_pending_and_resume(choose(0))
            .expect("accept the round-7 offer");
        assert_eq!(game.public.round, 8);
        assert_replays(&game);
    }
}
