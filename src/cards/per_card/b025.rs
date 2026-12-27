// B025 パン焼き棒 (Bread Paddle) - per-card definition (Issue #2854, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for B025 パン焼き棒 (Bread Paddle).
///
/// Minor improvement, cost 1 wood, 0 printed points, no prerequisites
/// (ledger `data/bga-card-base-ledger.csv` row B025; printed body:
/// 「このカードを出したときに、すぐに食料1を得る。職業カードを出すたびに、
/// 続けて「パンを焼く」のアクションが1回できる。」). Two effects:
///
/// 1. On play, immediately gain 1 food — the shared `CardEffect::OnPlayGain`.
/// 2. Each time the owner plays an occupation card, the owner may immediately
///    take 1 Bake Bread action — the dedicated
///    `CardEffect::AfterOccupationBakeBread`, fired from `dispatch_play`'s
///    occupation-play scan (the same belt as E089's occupation scan). The
///    grant rides the shared bake machinery: the shared
///    `engine::can_bake_bread` gate (grain in stock AND a baking improvement)
///    keeps the offer meaningful, the decision is the shared
///    `PendingKind::BakeBread` (A024 脱穀板's decision kind), and declining
///    (`PendingResolution::BakeBread { confirmed: false }`) is the printed
///    "may". B025 itself is a minor improvement, so its own play never
///    triggers the grant; only occupation plays AFTER B025 is in play do.
///
/// Spec: data/bga-card-specs/B025.json, test contract:
/// data/bga-card-tests/B025.json. The ledger keeps
/// `implementation_status: not_started` for this wave and the spec JSON must
/// match the ledger (`scripts/validate_bga_card_specs.py`), so the status
/// flip is left to the batch step that owns the ledger CSV.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B025".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![
            CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 1,
            },
            CardEffect::AfterOccupationBakeBread,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{card_set_for_game, CardEffect, CardKind, PostPlayDestination};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Improvement, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    const CARD: &str = "B025";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B025.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B025.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn b025_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "B025");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 1)]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 1,
            }, CardEffect::AfterOccupationBakeBread] => {}
            other => panic!("unexpected B025 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B025 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "パン焼き棒");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "wood", "amount": 1 }])
        );
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let on_play = &spec["effects"][0];
        assert_eq!(on_play["trigger"], "on_play");
        assert_eq!(on_play["steps"][0]["operation"], "gain_resource");
        assert_eq!(on_play["steps"][0]["params"]["good"], "food");
        assert_eq!(on_play["steps"][0]["params"]["amount"], 1);
        assert_eq!(on_play["optional"], false);
        assert_eq!(on_play["frequency"], "once_per_play");
        let after_occ = &spec["effects"][1];
        assert_eq!(after_occ["trigger"], "after_occupation");
        assert_eq!(after_occ["steps"][0]["operation"], "grant_action");
        assert_eq!(after_occ["steps"][0]["params"]["action"], "bake_bread");
        assert_eq!(after_occ["frequency"], "every_use");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("B025 contract");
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
        for required in ["B025-normal", "B025-occupation"] {
            assert!(contract.contains(&required), "{required} must stay");
        }
    }

    #[test]
    fn b025_is_collected_into_the_game_card_set() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which the registered game set chains:
        // the registered pool must contain B025 at every count.
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("B025 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Wood, 1)]);
            assert_eq!(card.points, 0);
        }
    }

    // ---------------- fixtures ----------------

    /// Occupations whose play never pauses or moves resources on the play
    /// itself (end-game bonuses / passives only): the trigger fixtures need
    /// the Lessons play to stay pause-free except for B025's own grant.
    fn inert_occupations(set: &crate::cards::CardSet, needed: usize) -> Vec<String> {
        let picks: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .filter(|c| {
                c.effects.iter().all(|e| {
                    matches!(
                        e,
                        CardEffect::EndGameBonus { .. }
                            | CardEffect::AllPlayerEndGameBonus { .. }
                            | CardEffect::Passive { .. }
                    )
                })
            })
            .map(|c| c.id.clone())
            .collect();
        assert!(
            picks.len() >= needed,
            "need {needed} on-play-inert occupations in the pool, found {}",
            picks.len()
        );
        picks
    }

    /// A 2-player game with explicit hands (7 occupations and 7 minors per
    /// seat, the hand-shape contract). Seat 0 leads its occupations with an
    /// on-play-inert one, so the Lessons plays in the trigger tests stay
    /// pause-free except for B025's own grant; seat 1 gets the second inert
    /// occupation. When `in_play`, B025 starts in seat 0's played area;
    /// otherwise it is out of play (not in any hand or the undealt pool —
    /// the owner test re-homes it to seat 1).
    fn game_with_b025(in_play: bool) -> (Game, [String; 2]) {
        let cards = card_set_for_game(2, true);
        assert!(
            cards.definition(CARD).is_some(),
            "B025 must join the 2-player pool"
        );
        let inert = inert_occupations(&cards, 2);
        let occupations: Vec<String> = cards
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != CARD)
            .map(|c| c.id.clone())
            .collect();
        let minors: Vec<String> = cards
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id != CARD)
            .map(|c| c.id.clone())
            .collect();
        assert!(
            occupations.len() >= 14 && minors.len() >= 13,
            "the pool must supply distinct hands for both seats"
        );
        let mut hand0: Vec<String> = vec![inert[0].clone()];
        let mut hand1: Vec<String> = vec![inert[1].clone()];
        for id in occupations
            .iter()
            .filter(|id| **id != inert[0] && **id != inert[1])
        {
            if hand0.len() < 7 {
                hand0.push(id.clone());
            } else if hand1.len() < 7 {
                hand1.push(id.clone());
            }
        }
        assert_eq!(hand0.len(), 7, "seat 0 needs 7 occupations");
        assert_eq!(hand1.len(), 7, "seat 1 needs 7 occupations");
        for id in minors.iter() {
            if hand0.len() < 13 {
                hand0.push(id.clone());
            } else if hand1.len() < 14 {
                hand1.push(id.clone());
            }
        }
        assert_eq!(hand0.len(), 13, "seat 0 needs 6 minors before B025");
        assert_eq!(hand1.len(), 14, "seat 1 needs 7 minors");
        hand0.push(CARD.to_owned()); // seat 0's 7th minor

        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            cards,
            vec![hand0, hand1],
            0,
        )
        .expect("game setup");
        // B025 leaves seat 0's hand: either into the played area (in play)
        // or out of the game entirely (control fixture).
        game.cards.hands[0].retain(|id| id != CARD);
        game.cards.undealt.retain(|id| id != CARD);
        if in_play {
            game.public.players[0].played_cards.push(CARD.to_owned());
        }
        (game, [inert[0].clone(), inert[1].clone()])
    }

    /// Equips seat `seat` for baking: one grain and a fireplace. A major
    /// improvement lives in exactly one place (the market starts with
    /// `Improvement::ALL`, `Game::validate` rejects duplicates), so the
    /// fireplace is moved off the market onto the player's table.
    fn equip_baker(game: &mut Game, seat: usize) {
        let market = &mut game.public.improvement_market;
        let pos = market
            .iter()
            .position(|imp| *imp == Improvement::Fireplace2)
            .expect("Fireplace2 starts in the improvement market");
        market.remove(pos);
        let player = &mut game.public.players[seat];
        player.improvements.push(Improvement::Fireplace2);
        player.supply.set(Good::Grain, 1);
    }

    fn play_occupation(card_id: &str) -> Action {
        Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: card_id.to_owned(),
            },
        }
    }

    // ---------------- play path ----------------

    /// Contract B025-normal: the play pays the printed 1 wood once and the
    /// owner immediately gains 1 food. The play itself grants no bake offer:
    /// B025 is not an occupation.
    #[test]
    fn b025_real_play_pays_one_wood_and_gains_one_food() {
        let (mut game, _inert) = game_with_b025(false);
        // Put B025 back into seat 0's hand for the play itself.
        game.cards.hands[0].insert(0, CARD.to_owned());
        {
            let owner = &mut game.public.players[0];
            owner.supply.set(Good::Wood, 3);
            owner.supply.set(Good::Food, 0);
        }

        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        })
        .expect("B025 playable with 1 wood");

        let owner = &game.public.players[0];
        assert_eq!(owner.supply.wood, 2, "the 1-wood cost is paid once");
        assert_eq!(owner.supply.food, 1, "on-play food gain == 1");
        assert!(owner.played_cards.iter().any(|id| id == CARD));
        assert!(!game.cards.hands[0].iter().any(|id| id == CARD));
        assert!(game.pending.is_none(), "no pause on the B025 play itself");
    }

    /// B025 is a minor improvement, not an occupation: even when its owner
    /// can bake, playing B025 itself only gains 1 food and never triggers the
    /// after-occupation Bake Bread grant.
    #[test]
    fn b025_own_play_never_offers_a_bake() {
        let (mut game, _inert) = game_with_b025(false);
        game.cards.hands[0].insert(0, CARD.to_owned());
        equip_baker(&mut game, 0);
        {
            let owner = &mut game.public.players[0];
            owner.supply.set(Good::Wood, 3);
            owner.supply.set(Good::Food, 0);
        }

        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        })
        .expect("B025 playable with 1 wood");

        let owner = &game.public.players[0];
        assert_eq!(owner.supply.food, 1, "on-play food gain == 1");
        assert_eq!(owner.supply.grain, 1, "no bake occurred");
        assert!(game.pending.is_none(), "no bake offer on B025's own play");
    }

    /// Contract B025-occupation: with B025 in play and the owner able to
    /// bake, playing an occupation pauses with the shared BakeBread decision
    /// for B025's owner; confirming performs the granted bake (1 grain ->
    /// 2 food with the fireplace), and the paused state round-trips through
    /// the save format.
    #[test]
    fn b025_occupation_play_offers_the_bake_and_confirming_bakes() {
        let (mut game, inert) = game_with_b025(true);
        equip_baker(&mut game, 0);

        let tr = game
            .apply_with_decisions(play_occupation(&inert[0]))
            .expect("Lessons occupation play");
        let pending = match tr {
            Transition::Paused(pending) => pending,
            other => panic!("B025 must offer the bake decision, got {other:?}"),
        };
        assert_eq!(pending.player, 0, "the offer goes to B025's owner");
        assert!(
            matches!(
                &pending.kind,
                PendingKind::BakeBread { source_card, .. } if source_card == CARD
            ),
            "unexpected pending kind: {:?}",
            pending.kind
        );
        assert!(
            matches!(
                &pending.kind,
                PendingKind::BakeBread { trigger_space, .. } if *trigger_space == Space::Lessons
            ),
            "B025's bake must carry the Lessons trigger space"
        );
        let food_before = game.public.players[0].supply.food;
        // The fixture reaches the paused state with direct setup edits (B025
        // already on the table, the fireplace moved off the market, grain in
        // stock), which the organic replay verification inside
        // `Game::load_json` cannot reconstruct: every recorded event's
        // prestate hash covers those rigging edits, so a replayed save would
        // always report a prestate mismatch. The save-format round-trip of
        // the paused state is therefore asserted through the canonical save
        // path itself: the stamped save JSON must deserialize back to an
        // identical state with the BakeBread decision intact (the same
        // save_json/deserialize idiom the web save path uses).
        let saved = game.save_json().expect("save");
        let restored = serde_json::from_str::<Game>(&saved).expect("deserialize the save");
        assert_eq!(
            restored.state_hash(),
            game.state_hash(),
            "the paused B025 bake decision must round-trip"
        );
        assert_eq!(restored.integrity_hash(), game.integrity_hash());
        let restored_pending = restored.pending.as_ref().expect("pause survives the save");
        assert_eq!(restored_pending.player, 0);
        assert!(
            matches!(
                &restored_pending.kind,
                PendingKind::BakeBread { source_card, .. } if source_card == CARD
            ),
            "unexpected restored pending kind: {:?}",
            restored_pending.kind
        );

        game.resolve_pending_and_resume(PendingResolution::BakeBread { confirmed: true })
            .expect("resolve the granted bake");
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.grain, 0, "the granted bake uses the grain");
        assert_eq!(
            owner.supply.food,
            food_before + 2,
            "fireplace bake: 1 grain -> 2 food"
        );
    }

    /// Declining the offer is the printed "may": nothing is baked and no
    /// resource moves.
    #[test]
    fn b025_declining_the_bake_keeps_food_and_grain() {
        let (mut game, inert) = game_with_b025(true);
        equip_baker(&mut game, 0);

        let tr = game
            .apply_with_decisions(play_occupation(&inert[0]))
            .expect("Lessons occupation play");
        assert!(
            matches!(&tr, Transition::Paused(p) if p.player == 0),
            "the bake offer must go to B025's owner, got {tr:?}"
        );
        let food_before = game.public.players[0].supply.food;

        game.resolve_pending_and_resume(PendingResolution::BakeBread { confirmed: false })
            .expect("decline the granted bake");
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.grain, 1, "declining keeps the grain");
        assert_eq!(owner.supply.food, food_before, "declining gains nothing");
    }

    /// Without grain (or a baking improvement) the grant never pauses: the
    /// shared can_bake_bread gate keeps the decision meaningful.
    #[test]
    fn b025_does_not_offer_when_the_owner_cannot_bake() {
        let (mut game, inert) = game_with_b025(true);
        equip_baker(&mut game, 0);
        game.public.players[0].supply.set(Good::Grain, 0);

        let tr = game
            .apply_with_decisions(play_occupation(&inert[0]))
            .expect("Lessons occupation play");
        assert!(
            matches!(tr, Transition::Completed),
            "no bake offer without grain, got {tr:?}"
        );
        assert!(game.pending.is_none());
    }

    /// The grant is owner-only: B025 in seat 1's played area never offers
    /// seat 0's occupation play a bake (the offer's owner seat is separately
    /// pinned by the confirm test's `pending.player == 0` assertion).
    #[test]
    fn b025_does_not_trigger_for_other_players_occupation_plays() {
        let (mut game, inert) = game_with_b025(false);
        // B025 belongs to seat 1 here, seat 0 does the occupation play.
        game.cards.hands[1].retain(|id| id != CARD);
        game.public.players[1].played_cards.push(CARD.to_owned());
        equip_baker(&mut game, 0);

        let tr = game
            .apply_with_decisions(play_occupation(&inert[0]))
            .expect("Lessons occupation play");
        assert!(
            matches!(tr, Transition::Completed),
            "another owner's B025 must not offer seat 0 a bake, got {tr:?}"
        );
        assert!(game.pending.is_none());
    }
}
