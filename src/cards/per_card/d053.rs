// D053 Tea House - per-card definition (Issue #3460).
// Plain line comments only: this file is pulled in via include! inside a
// generated mod block, where inner doc comments fail with E0753.
//
// Identity (data/bga-card-base-ledger.csv row D053 and
// data/bga-card-specs/D053.json, which agree): minor improvement, play cost
// 1 wood + 1 stone, prerequisite "play in round 6 or later", 2 printed
// victory points, post_play = played_area, eligible at 2, 3 and 4 players.
//
// Printed effect, in my own words (the verbatim transcription stays in the
// ledger card_text column): once per round, the owner may skip placing
// their second person of the round and take 1 food instead; the skipped
// person stays unplaced and can be placed on a later turn in the same round.
//
// Wiring (the D024 declarable-offer pattern, no new CardEffect variant):
// effects carries only the MinimumRound(6) play prerequisite. The body
// is wired in the engine by played-card id, like D024: at the start of the
// owner's second-person work turn (exactly one worker placed this round,
// this card not yet used this round, and another player still holding an
// unplaced person so the turn genuinely passes), legal_anytime_actions
// offers a FreeAction::CardAnytime { card_id: "D053", effect_index: 0,
// payload: Simple } in src/engine/anytime.rs; declaring it
// (Game::declare_d053 in src/engine/work.rs) pays 1 food, records the
// once-per-round use in public.card_uses (cleared every round start, the
// D150 cap position) and advances the work turn to the next player with a
// person left, leaving workers_placed untouched so the same person is
// placed on a later turn of the round. Skipping is optional: placing a
// worker without declaring consumes the offer for that turn, and with the
// once-per-round cap recorded there is no second offer that round.
//
// Registration: build.rs auto-collects this file into
// all_per_card_definitions(). Like D024, the id is dropped from the
// verified_band_a_cards() per-card chain (see src/cards/band_a.rs), so
// D053 stays out of the default registry deal pools and the protected
// seeded deals keep their composition; the engine wiring is live whenever
// a game's card set carries the definition, and the tests below play the
// card and exercise the effect through that ordinary path.
//
// Sources checked (2026-12-26; AGENTS.md #3). My own words; no rulebook PDF,
// card image or card text is added to the repository or the PR.
// - Primary in-repo authority: ledger row D053 (cost wood 1 + stone 1,
//   round-6-or-later prerequisite, 2 points, card_text as paraphrased
//   above) and data/bga-card-specs/D053.json (review.status =
//   "needs_resolution" with the skip-mechanism gap recorded in
//   review.unresolved_fields; the spec JSON and ledger stay untouched, so
//   their not_started records keep agreeing per
//   scripts/validate_bga_card_specs.py - the status flip belongs to the
//   ledger batch step, D134/E062 precedent).
// - Official: docs/rule-decisions.md records the official appendix
//   (2016 revised edition appendix, p.5 "Skipping") reading - the skipped
//   person is not lost and is placed on a following turn in the same round,
//   which is exactly the turn-pass implemented here.
// - Unofficial (cross-check only, never sole authority): the Agricola
//   Revised Edition Unofficial Compendium (reedstonefood.com/agricola/
//   compendium, checked 2026-12-26) prints the same effect for Tea House
//   (D053) with a "(FotM)" note barring use when more people would follow
//   the second without another player placing in between; that note is
//   unofficial, has no primary-source confirmation here, and is NOT
//   implemented - it stays recorded below as unresolved. The third-party
//   AgricolaDB card page (db.agricolajp.dev/AG2/card/D053, checked
//   2026-12-26) repeats the same cost, points and effect text.
// - Still open, therefore NOT decided here: (1) the FotM follow-up-person
//   restriction above; (2) interaction with same-turn consecutive
//   placements (B024 lasso), where "second person" vs "second turn" is
//   contested in unofficial discussion - this implementation only offers
//   the skip at an ordinary OwnTurnBeforeWork turn start with exactly one
//   worker placed, so a lasso second placement inside one turn never sees
//   the offer. The spec JSON keeps its existing unresolved record for the
//   skip mechanism; the card is not declared bga_checked.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for D053 Tea House.
///
/// Minor improvement, cost 1 wood + 1 stone, 2 printed points, playable
/// from round 6 (CardRequirement::MinimumRound(6)). The skip effect is
/// wired by played-card id in the engine (see the file header), so the
/// only declared effect is the play prerequisite.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D053".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1), (Good::Stone, 1)],
        points: 2,
        effects: vec![CardEffect::Prerequisite {
            rule: CardRequirement::MinimumRound(6),
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, play, verified_basic_card_set,
        CardEffect, CardKind, CardRequirement, CardSet, PostPlayDestination,
    };
    use crate::engine::{Action, AnytimePayload, Detail, FreeAction};
    use crate::model::{Config, Game, Good, Player, Space};

    const CARD: &str = "D053";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D053.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D053.json"
    ));

    fn declare_action() -> FreeAction {
        FreeAction::CardAnytime {
            card_id: CARD.to_owned(),
            effect_index: 0,
            payload: AnytimePayload::Simple,
        }
    }

    fn work(game: &mut Game, space: Space) {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("worker placement applies");
    }

    /// 2-player game where both seats have 3 family members and seat 0
    /// holds D053 in the played area (injected, D024-style; the round-6
    /// play gate itself is proven through can_play/play below).
    /// The round is opened with the mutated family counts so the work
    /// quotas are [3, 3].
    fn d053_game(seed: u64) -> Game {
        let mut set = verified_basic_card_set(2).expect("verified 2-player set");
        set.definitions.push(card_definition());
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("D053 scenario game setup");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.players[0].family = 3;
        game.public.players[1].family = 3;
        game.public.players[0].played_cards.push(CARD.to_owned());
        // The injected played card carries its printed 2 points, exactly as
        // a real play would have credited them; otherwise the full-state
        // validator rejects the scenario as a card-score mismatch.
        game.public.players[0].card_points += card_definition().points;
        game.public.start_player = 0;
        game.start_round().expect("round 1 start");
        assert_eq!(game.public.work_quota, vec![3, 3]);
        assert_eq!(game.public.active_player, 0);
        game
    }

    #[test]
    fn d053_definition_matches_the_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 1), (Good::Stone, 1)]);
        assert_eq!(definition.points, 2);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(definition.effects.len(), 1);
        let CardEffect::Prerequisite { rule } = &definition.effects[0] else {
            panic!("D053's only declared effect is the play prerequisite");
        };
        assert_eq!(*rule, CardRequirement::MinimumRound(6));

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D053 spec is valid JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([
                { "good": "wood", "amount": 1 },
                { "good": "stone", "amount": 1 }
            ])
        );
        assert_eq!(spec["play"]["printed_points"], 2);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("D053 contract is valid JSON");
        let ids: Vec<_> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .filter_map(|case| case["id"].as_str())
            .collect();
        assert_eq!(ids, vec!["D053-cost-prereq"]);
    }

    /// Collected exactly once by build.rs. Like D024, D053 stays out of
    /// the default registry deal pools for now: registering it would
    /// reshuffle the seeded deals pinned by the protected integration
    /// fixtures. The engine wiring is live whenever a game's card set
    /// carries the definition (the scenario tests below push it in).
    #[test]
    fn d053_is_collected_once_but_stays_out_of_default_deal_pools() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        for players in 2..=4usize {
            assert!(
                card_set_for_game(players, true).definition(CARD).is_none(),
                "{players}-player default pool keeps its seeded composition"
            );
        }
    }

    /// Contract D053-cost-prereq (play side): the printed wood+stone cost
    /// and the round-6 prerequisite gate the play through the ordinary
    /// can_play/play path.
    #[test]
    fn d053_play_needs_round6_and_both_printed_costs() {
        let definition = card_definition();
        let set = CardSet {
            definitions: vec![definition.clone()],
        };
        let mut player = Player::new(0, 0);
        player.supply.set(Good::Wood, 1);
        player.supply.set(Good::Stone, 1);
        assert!(!can_play(&set, &definition, &player, 5, 0), "round-6 gate");
        assert!(can_play(&set, &definition, &player, 6, 0));
        assert!(can_play(&set, &definition, &player, 14, 0));

        player.supply.set(Good::Stone, 0);
        assert!(
            !can_play(&set, &definition, &player, 6, 0),
            "stone required"
        );
        let before = player.clone();
        let mut hand = vec![CARD.to_owned()];
        assert!(play(
            &set,
            &mut hand,
            &mut player,
            CARD,
            CardKind::MinorImprovement,
            6,
            0
        )
        .is_err());
        assert_eq!(hand, vec![CARD.to_owned()], "the card stays in hand");
        assert_eq!(player, before, "a refused play changes nothing");

        player.supply.set(Good::Stone, 1);
        play(
            &set,
            &mut hand,
            &mut player,
            CARD,
            CardKind::MinorImprovement,
            6,
            0,
        )
        .expect("playing D053 succeeds");
        assert!(hand.is_empty());
        assert_eq!(player.played_cards, vec![CARD]);
        assert_eq!(player.card_points, 2, "the printed 2 points land");
        assert_eq!(player.supply.get(Good::Wood), 0, "wood paid");
        assert_eq!(player.supply.get(Good::Stone), 0, "stone paid");
    }

    /// Ordinary game path: at the owner's second-person turn the skip is
    /// offered; declaring it pays 1 food, does not consume the person,
    /// passes the turn, and the same person is placed on the owner's
    /// later turn in the same round.
    #[test]
    fn d053_skip_second_person_pays_food_and_defers_the_placement() {
        let mut game = d053_game(3460);
        work(&mut game, Space::Forest);
        work(&mut game, Space::ClayPit);
        assert_eq!(game.public.active_player, 0);
        assert_eq!(game.public.workers_placed, vec![1, 1]);

        let declare = declare_action();
        assert!(
            game.legal_anytime_actions(0).contains(&declare),
            "the skip is offered at the second-person turn"
        );
        assert!(!game.legal_anytime_actions(1).contains(&declare));

        let food_before = game.public.players[0].supply.get(Good::Food);
        game.apply_free(0, declare.clone())
            .expect("declare D053 skip");
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_before + 1,
            "skipping pays 1 food"
        );
        assert_eq!(
            game.public.workers_placed,
            vec![1, 1],
            "the skipped person is not consumed"
        );
        assert_eq!(game.public.active_player, 1, "the turn passes");
        assert_eq!(game.public.card_uses.get(CARD).copied(), Some(1));

        work(&mut game, Space::DayLaborer);
        assert_eq!(game.public.active_player, 0);
        work(&mut game, Space::ReedBank);
        assert_eq!(
            game.public.workers_placed,
            vec![2, 2],
            "the deferred second person is placed on the later turn (seat 1 placed its second person meanwhile)"
        );

        work(&mut game, Space::MeetingPlace);
        assert_eq!(game.public.active_player, 0);
        assert!(
            !game.legal_anytime_actions(0).contains(&declare),
            "no second skip on the third-person turn"
        );
        game.validate().expect("valid state after the skip");
    }

    /// Condition-out cases on the ordinary path: no offer on the first
    /// person's turn, declaring there is refused without paying food, and
    /// the once-per-round cap blocks a repeat offer after the skip is
    /// spent (the deferred placement itself stays legal).
    #[test]
    fn d053_skip_is_refused_outside_the_second_person_turn() {
        let mut game = d053_game(3461);
        let declare = declare_action();
        assert!(
            !game.legal_anytime_actions(0).contains(&declare),
            "no offer on the first person's turn"
        );
        let food_before = game.public.players[0].supply.get(Good::Food);
        assert!(
            game.apply_free(0, declare.clone()).is_err(),
            "declaring the skip is refused"
        );
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_before,
            "a refused skip pays nothing"
        );
        assert_eq!(game.public.workers_placed, vec![0, 0]);

        work(&mut game, Space::Forest);
        work(&mut game, Space::ClayPit);
        game.apply_free(0, declare.clone())
            .expect("declare D053 skip");
        work(&mut game, Space::DayLaborer);
        assert_eq!(game.public.active_player, 0);
        assert!(
            !game.legal_anytime_actions(0).contains(&declare),
            "the once-per-round cap blocks a repeat offer even though the deferred person is still unplaced"
        );
        let food_after_skip = game.public.players[0].supply.get(Good::Food);
        assert!(game.apply_free(0, declare.clone()).is_err());
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_after_skip,
            "no second food payment"
        );
        work(&mut game, Space::ReedBank);
        assert_eq!(game.public.workers_placed, vec![2, 2]);
        game.validate()
            .expect("valid state after the refused repeat");
    }
}
