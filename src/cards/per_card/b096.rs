// B096 養樹園の指物師 (Tree Farm Joiner) - per-card definition (Issue #3341).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source for this card):
//   「この先の奇数ラウンドスペース2つに木材1ずつ置く。各ラウンドのはじめに
//     その木材を得て、その直後に「小さい進歩」アクションを得る。」
// On play, place 1 wood on each of the next 2 odd-numbered round spaces. At
// the start of each of those rounds the owner takes that wood and immediately
// gets a Minor Improvement action.
//
// Cost: none, 0 printed points, no prerequisite (ledger row B096; eligible
// 2/3/4 players = yes), played area.
//
// Both halves are existing engine vocabulary, so no new effect variant and no
// shared-infrastructure change is needed:
// - the placement half is the shared `OnPlayPlaceOnRoundSpaces` handler with
//   `RoundSpaceTargets::NextOdd { count: 2 }`. That is the target the audited
//   future-round matrix already records for this card
//   (`future_round_policy_ops::audited_seven_card_matrix`,
//   `ReservationTargetSpec::NextNOddRounds(2)`), and it matches the spec
//   (data/bga-card-specs/B096.json, `rounds_ahead: "next_2_odd"`). Round
//   numbers past 14 are dropped by `RoundSpaceTargets::resolve`, never
//   clamped, so a late play simply marks fewer spaces.
// - the wood materialises from the general supply (`from_supply: false`), like
//   every other place-on-round-space card: nothing leaves the owner's stock at
//   play time.
// - the round-start half is the shared action-bearing delivery pair: the
//   payload `RoundSpacePayload::Good { good: Wood, amount: 1 }` carries
//   `RoundSpaceAction::ChooseAction { options: [MinorImprovement] }`, so the
//   round opening queues the reservation as `PendingKind::RoundSpace`
//   (`Game::queue_due_round_space` -> `Game::execute_round_space_delivery`),
//   which credits the wood and then offers the printed Minor Improvement
//   action. `src/round_boundary.rs::live_web_round_space_entry` already names
//   exactly this shape for "B096" (wood payload + Minor Improvement option),
//   so the Web round-boundary form publishes the offer with no new entry.
//   No `StartRoundCollectOwnRoundSpace` sibling is added: that collector
//   deliberately leaves action-bearing deliveries in place (they are consumed
//   by the pending resolution above), so adding it would be inert.
//
// The legacy `HardCluster2Card::B096TreeFarmJoiner` arm in
// src/hard_cluster_2_ops.rs remains for serde/replay compatibility with old
// saves, but its definition leaves `cluster_two_cards()` - this file is the
// canonical definition and rejoins the band-A chain (and with it the default
// registry deal pool, per ledger eligibility) through build.rs.
// Spec: data/bga-card-specs/B096.json; contract cases:
// data/bga-card-tests/B096.json (`B096-place-wood-odd-rounds`,
// `B096-odd-round-start-wood-and-minor-improvement`).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets};
use crate::model::{Good, RoundSpaceAction, RoundSpaceGrantedAction, RoundSpacePayload};

/// Returns the CardDefinition for B096 養樹園の指物師 (Tree Farm Joiner).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B096".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::NextOdd { count: 2 },
            payloads: vec![RoundSpacePayload::Good {
                good: Good::Wood,
                amount: 1,
            }],
            action: Some(RoundSpaceAction::ChooseAction {
                options: vec![RoundSpaceGrantedAction::MinorImprovement],
            }),
            from_supply: false,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_events::dispatch_play;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, CardDefinition, CardEffect, CardKind,
        CardSet, PostPlayDestination, RoundSpaceTargets,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{
        Config, Game, Good, Player, RoundSpaceAction, RoundSpaceGrantedAction, RoundSpacePayload,
        Space,
    };
    use crate::pending::{PendingKind, PendingResolution};
    use std::collections::{BTreeMap, BTreeSet};

    const CARD: &str = "B096";
    /// Fixture-only Minor Improvement: no cost, no prerequisite, no effect. It
    /// stands in for "a minor improvement from hand" in the granted-action
    /// test without pulling another card's engine wiring in.
    const FIXTURE_MINOR: &str = "TEST_B096_MINOR";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B096.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B096.json"
    ));

    fn wood() -> RoundSpacePayload {
        RoundSpacePayload::Good {
            good: Good::Wood,
            amount: 1,
        }
    }

    fn minor_improvement_option() -> RoundSpaceAction {
        RoundSpaceAction::ChooseAction {
            options: vec![RoundSpaceGrantedAction::MinorImprovement],
        }
    }

    fn printed_effect() -> CardEffect {
        CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::NextOdd { count: 2 },
            payloads: vec![wood()],
            action: Some(minor_improvement_option()),
            from_supply: false,
        }
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn b096_definition_matches_the_printed_card_and_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(definition.effects, vec![printed_effect()]);

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B096 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "養樹園の指物師");
        assert_eq!(spec["identity"]["name_en"], "Tree Farm Joiner");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }
        // Printed effect order: placement first, then the round-start payout
        // with its granted action.
        let placement = &spec["effects"][0];
        assert_eq!(placement["trigger"], "on_play");
        assert_eq!(placement["steps"][0]["params"]["rounds_ahead"], "next_2_odd");
        let collection = &spec["effects"][1];
        assert_eq!(collection["trigger"], "round_start");
        assert_eq!(collection["steps"][1]["params"]["action"], "minor_improvement");

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("B096 contract");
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
        assert_eq!(
            contract,
            vec![
                "B096-place-wood-odd-rounds",
                "B096-odd-round-start-wood-and-minor-improvement",
            ]
        );
    }

    // Issue #3341 completion condition: the definition is auto-collected by
    // build.rs and registered exactly once (the experimental cluster-two set
    // no longer carries a second literal).
    #[test]
    fn b096_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
    }

    // build.rs collects src/cards/per_card/*.rs into
    // all_per_card_definitions(), which verified_band_a_cards() chains: the
    // registered game set must therefore contain B096 at every player count.
    #[test]
    fn b096_is_collected_into_the_game_card_set() {
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("B096 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::Occupation);
            assert_eq!(card.cost, vec![]);
            assert_eq!(card.points, 0);
            assert_eq!(card.effects, vec![printed_effect()]);
        }
    }

    // ---------------- play legality ----------------

    /// The printed card has no cost and no prerequisite: any round is legal.
    #[test]
    fn b096_needs_no_cost_and_no_round_gate() {
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let card = set.definition(CARD).expect("B096 in set");
        for round in [1_u8, 7, 14] {
            let playable = can_play(&set, card, &Player::new(0, 0), round, 0);
            assert!(playable, "round {round}");
        }
    }

    // ---------------- dispatch harness (D045 shape) ----------------

    /// Pays nothing (no printed cost) and runs the on-play dispatch for a
    /// single player, mirroring the B119 harness.
    fn play_card_in_round(
        set: &CardSet,
        player: &mut Player,
        card_id: &str,
        round: u8,
    ) -> Result<(), String> {
        let def = set
            .definition(card_id)
            .ok_or_else(|| format!("missing card {card_id}"))?;
        if !can_play(set, def, player, round, 0) {
            return Err(format!("cannot play {card_id}"));
        }
        for &(good, amount) in &def.cost {
            let cur = player.supply.get(good);
            player.supply.set(good, cur - amount);
        }
        player.played_cards.push(card_id.to_owned());
        let mut cards = crate::cards::CardState::default();
        let mut players = vec![player.clone()];
        let mut improvement_market = Vec::new();
        let mut delayed_well = BTreeMap::new();
        let used_spaces = BTreeSet::new();
        let mut event_budget = 64;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_play(
            set,
            0,
            card_id,
            0,
            &mut cards,
            &mut players,
            &mut improvement_market,
            &mut delayed_well,
            round,
            &used_spaces,
            &mut event_budget,
            &mut card_uses,
            &card_use_limits,
            &mut pending,
            false,
        )?;
        *player = players.into_iter().next().unwrap();
        Ok(())
    }

    fn b096_set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    fn marked_rounds(player: &Player) -> Vec<u8> {
        player.round_space_deliveries.keys().copied().collect()
    }

    fn assert_wood_with_minor_offer(player: &Player, round: u8) {
        let deliveries = player
            .round_space_deliveries
            .get(&round)
            .unwrap_or_else(|| panic!("round {round} must be marked"));
        assert_eq!(deliveries.len(), 1, "one delivery on round {round}");
        assert_eq!(deliveries[0].payload, wood(), "round {round} carries 1 wood");
        assert_eq!(
            deliveries[0].action,
            Some(minor_improvement_option()),
            "round {round} grants the Minor Improvement action"
        );
        assert_eq!(deliveries[0].card_id, CARD);
    }

    // ---------------- placement half ----------------

    /// `B096-place-wood-odd-rounds`: played in round 2, the next two
    /// odd-numbered round spaces (3 and 5) each carry 1 wood, the owner's
    /// stock is untouched at play time (the wood comes from the supply), and
    /// the even round-4 space stays empty.
    #[test]
    fn b096_marks_the_next_two_odd_round_spaces() {
        let set = b096_set();
        let mut player = Player::new(0, 0);
        player.supply.wood = 3;
        play_card_in_round(&set, &mut player, CARD, 2).unwrap();

        assert_eq!(marked_rounds(&player), vec![3, 5]);
        for round in [3_u8, 5] {
            assert_wood_with_minor_offer(&player, round);
        }
        assert!(
            !player.round_space_deliveries.contains_key(&4),
            "even round spaces are never marked"
        );
        assert_eq!(player.supply.wood, 3, "no wood leaves the stock on play");
        assert_eq!(player.played_cards, vec![CARD]);
    }

    /// The marked rounds are the ODD ones after the play round, so neither the
    /// parity of the play round nor being on an odd space shifts the
    /// schedule: rounds 4 -> 5 and 7, rounds 3 -> 5 and 7.
    #[test]
    fn b096_skips_the_current_round_and_even_rounds() {
        let set = b096_set();

        let mut from_four = Player::new(0, 0);
        play_card_in_round(&set, &mut from_four, CARD, 4).unwrap();
        assert_eq!(marked_rounds(&from_four), vec![5, 7]);

        let mut from_three = Player::new(0, 0);
        play_card_in_round(&set, &mut from_three, CARD, 3).unwrap();
        assert_eq!(
            marked_rounds(&from_three),
            vec![5, 7],
            "the round the card is played in is not marked"
        );
    }

    /// The game has 14 rounds; a late play marks only the odd round spaces
    /// that still exist, never a round 15 and never a clamped round 14.
    #[test]
    fn b096_late_play_drops_marks_past_round_14() {
        let set = b096_set();

        let mut from_twelve = Player::new(0, 0);
        play_card_in_round(&set, &mut from_twelve, CARD, 12).unwrap();
        assert_eq!(marked_rounds(&from_twelve), vec![13]);

        let mut from_thirteen = Player::new(0, 0);
        play_card_in_round(&set, &mut from_thirteen, CARD, 13).unwrap();
        assert!(
            from_thirteen.round_space_deliveries.is_empty(),
            "no odd round space remains after round 13"
        );

        let mut last = Player::new(0, 0);
        play_card_in_round(&set, &mut last, CARD, 14).unwrap();
        assert!(last.round_space_deliveries.is_empty());
        assert_eq!(last.played_cards, vec![CARD]);
    }

    // ---------------- round-start half (production path) ----------------

    fn fixture_minor() -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: FIXTURE_MINOR.to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    /// Seat 0 holds B096 plus the fixture minor; both hands carry the printed
    /// 7 occupations + 7 minor improvements so the deal survives
    /// `CardState::from_hands`.
    fn b096_game(seed: u64) -> Game {
        let mut set = card_set_for_game(2, true);
        assert!(
            set.definition(CARD).is_some(),
            "B096 joins the pool through the per-card collection"
        );
        set.definitions.push(fixture_minor());
        let mut occupations: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation && card.id != CARD)
            .map(|card| card.id.clone())
            .collect();
        occupations.sort();
        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement && card.id != FIXTURE_MINOR)
            .map(|card| card.id.clone())
            .collect();
        minors.sort();
        assert!(
            occupations.len() >= 13 && minors.len() >= 13,
            "the default pool must fill two 7+7 hands"
        );
        let mut hands = vec![vec![CARD.to_owned()], Vec::new()];
        hands[0].extend(occupations.iter().take(6).cloned());
        hands[0].push(FIXTURE_MINOR.to_owned());
        hands[0].extend(minors.iter().take(6).cloned());
        hands[1].extend(occupations.iter().skip(6).take(7).cloned());
        hands[1].extend(minors.iter().skip(6).take(7).cloned());
        let config = Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        };
        Game::with_cards_and_hands_with_start_player(config, set, hands, 0)
            .expect("B096 scenario game setup")
    }

    fn owner_wood(game: &Game) -> u32 {
        game.public.players[0].supply.wood
    }

    fn owner_marked(game: &Game, round: u8) -> bool {
        let player = &game.public.players[0];
        player.round_space_deliveries.contains_key(&round)
    }

    fn owner_played(game: &Game, card_id: &str) -> bool {
        let player = &game.public.players[0];
        player.played_cards.iter().any(|id| id == card_id)
    }

    fn owner_hand_has(game: &Game, card_id: &str) -> bool {
        let hand = &game.cards.hands[0];
        hand.iter().any(|id| id == card_id)
    }

    fn play_b096(game: &mut Game) {
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.to_owned(),
            },
        })
        .expect("B096 has no cost and no prerequisite");
    }

    /// `B096-odd-round-start-wood-and-minor-improvement`: played in round 1,
    /// the round-2 opening stays silent, the round-3 opening queues the
    /// reservation, and resolving it credits 1 wood BEFORE it applies the
    /// granted Minor Improvement play. The round-5 marking survives for its
    /// own opening.
    #[test]
    fn b096_round_start_grants_the_wood_then_the_minor_improvement() {
        let mut game = b096_game(96);
        play_b096(&mut game);
        let stock = owner_wood(&game);
        assert_eq!(marked_rounds(&game.public.players[0]), vec![3, 5]);

        game.start_round().expect("round 2 opens");
        assert_eq!(game.public.round, 2);
        assert!(game.pending().is_none(), "no B096 wood on an even round");
        assert_eq!(owner_wood(&game), stock);

        game.start_round().expect("round 3 opens");
        assert_eq!(game.public.round, 3);
        let pending = game
            .pending()
            .expect("the round-3 opening offers the reserved wood and action");
        assert_eq!(pending.player, 0);
        assert!(
            matches!(&pending.kind, PendingKind::RoundSpace { entries, .. } if entries.len() == 1),
            "one due reservation this round"
        );

        let minor = Detail::PlayMinor {
            card_id: FIXTURE_MINOR.to_owned(),
        };
        let resolution = PendingResolution::RoundSpace {
            entry: 0,
            detail: Some(minor),
        };
        let outcome = game.resolve_pending_and_resume(resolution);
        assert!(outcome.is_ok(), "the granted Minor Improvement is accepted");

        assert_eq!(
            owner_wood(&game),
            stock + 1,
            "the reserved wood is gained at the start of the round"
        );
        assert!(owner_played(&game, FIXTURE_MINOR), "played from hand");
        assert!(!owner_marked(&game, 3), "the round-3 marker is consumed");
        assert!(owner_marked(&game, 5), "the round-5 marker remains");
    }

    /// The wood is not optional (the printed sentence takes it and only THEN
    /// offers the action), so declining the granted Minor Improvement still
    /// credits the wood, and both odd round spaces pay out once each.
    #[test]
    fn b096_declining_the_minor_improvement_keeps_the_wood() {
        let mut game = b096_game(96);
        play_b096(&mut game);
        let stock = owner_wood(&game);

        game.start_round().expect("round 2 opens");
        game.start_round().expect("round 3 opens");
        let pending = game.pending().expect("round 3 offers the reserved wood");
        assert!(matches!(&pending.kind, PendingKind::RoundSpace { .. }));

        let decline = PendingResolution::RoundSpace {
            entry: 0,
            detail: None,
        };
        let outcome = game.resolve_pending_and_resume(decline);
        assert!(outcome.is_ok(), "declining the granted action is legal");
        assert_eq!(owner_wood(&game), stock + 1, "the wood is not optional");
        assert!(owner_hand_has(&game, FIXTURE_MINOR), "the hand keeps it");

        game.start_round().expect("round 4 opens");
        assert!(game.pending().is_none(), "round 4 was never marked");
        game.start_round().expect("round 5 opens");
        assert_eq!(
            owner_wood(&game),
            stock + 1,
            "the wood is credited when its reservation resolves"
        );
        let second = PendingResolution::RoundSpace {
            entry: 0,
            detail: None,
        };
        let outcome = game.resolve_pending_and_resume(second);
        assert!(outcome.is_ok(), "the second reservation resolves too");
        assert_eq!(owner_wood(&game), stock + 2, "both odd rounds paid");
        assert!(game.public.players[0].round_space_deliveries.is_empty());
    }
}
