// B032 煮沸釜 (Kettle) - per-card definition (Issue #2871, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source for this card):
//   「いつでも小麦1/3/5を、食料3/4/5とボーナス0/1/2点に交換できる。」
// At any time, you may exchange 1/3/5 grain for 3/4/5 food and 0/1/2 bonus
// points. Prerequisite (ledger `prerequisite` column): 小麦畑1 — at least one
// field growing grain. Cost: 1 clay (ledger `clay:1`). Points: 0.
//
// Mechanism: the V10 anytime free-action exchange family
// (`docs/vocab-design/anytime-free-actions.md`; B032 is class A2, the
// multi-rate exchange class shared with D162 レンガ焼き). The three printed
// rates are discrete alternatives — an intermediate amount is not an exchange
// rate and one exchange pays exactly one tier — so the card rides a dedicated
// `AnytimeActionKind::KettleGrainExchange` appended at the enum tail, with the
// chosen tier carried as `AnytimePayload::KettleTier` (the same
// embedded-domain-type payload shape as `FarmAnimalExchange`). The tier math
// (1 grain → 3 food + 0 points, 3 → 4 + 1, 5 → 5 + 2) stays in the
// pure-domain mirror `anytime_free_action_ops::apply_kettle_conversion`
// (`KettleTier`/`kettle_tier_spec`), which this engine arm calls so the
// printed rates have one source of truth; the bonus points land in
// `Player::bonus_points` (counted at final scoring, the B132/E098 pattern,
// never in `card_points` which must equal the printed-points sum of played
// cards). Declared windows follow the `any_active_window` normalization of
// the design doc §5.2/§5.3 (own turn before/after work + both harvest
// sub-windows): a grain→food conversion is a feeding-window tool, like C139.
// The engine only opens the two own-turn windows until the V10 boundary
// wiring lands (Issue #2636), so the harvest sub-windows are declared but not
// yet exercised through `apply_free`. Frequency is unlimited and each use is
// a reversible local conversion (`CommitBoundary::ReversibleUntilBarrier`,
// like C139/D162); batching tiers into one action stays off so every
// exchange is one printed rate.
//
// Prerequisite 小麦畑1 maps to `CardRequirement::MinimumFieldsWithCrop`
// (the C014 藁屋根 precedent for the same "grain field" prerequisite family:
// at least one physical or declared card field currently growing grain).
//
// Sources: ledger card_text + prerequisite column
// (data/bga-card-base-ledger.csv) and agricola.cloudfree.jp ?p=3225 (the BGA
// wiki card page the spec references cite), which agree on the printed
// effect. The tail-append + `#[serde(default)]`-style backward-compatible
// enum extension used for the new vocabulary variants follows the serde
// official documentation (https://serde.rs/attr-default.html): missing
// payload/variant data never changes the deserialization of older saved
// games. Spec: data/bga-card-specs/B032.json. Test contract:
// data/bga-card-tests/B032.json (B032-exchange-1 / B032-exchange-3 /
// B032-exchange-5).

use crate::cards::{
    AnytimeActionKind, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind, CardDefinition,
    CardEffect, CardKind, CardRequirement, CommitBoundary, PostPlayDestination,
};
use crate::model::{Crop, Good};

/// Returns the CardDefinition for B032 煮沸釜 (Kettle).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B032".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Clay, 1)],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumFieldsWithCrop {
                    crop: Crop::Grain,
                    number: 1,
                },
            },
            CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![
                    AnytimeWindowKind::OwnTurnBeforeWork,
                    AnytimeWindowKind::OwnTurnAfterWork,
                    AnytimeWindowKind::HarvestFeeding,
                    AnytimeWindowKind::HarvestBeforeBreeding,
                ],
                frequency: AnytimeFrequency::Unlimited,
                commit_boundary: CommitBoundary::ReversibleUntilBarrier,
                triggers_downstream: false,
                action: AnytimeActionKind::KettleGrainExchange,
            }),
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::anytime_free_action_ops::{kettle_tier_spec, KettleTier};
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, prerequisites_met,
        verified_basic_card_set, CardEffect, CardKind, CardRequirement, CardSet,
    };
    use crate::engine::{Action, ActionWindow, AnytimePayload, Detail, FreeAction};
    use crate::model::{Config, Crop, Game, Good, Space, Tile};

    /// Seat 0 owns B032 and sits on one growing grain field (the printed
    /// 小麦畑1 prerequisite, satisfied by construction for the exchange
    /// tests; the a071 game-fixture shape).
    fn game_with_b032(grain: u32) -> Game {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let config = Config {
            players: 2,
            seed: 32,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != "B032");
        }
        game.cards.undealt.retain(|id| id != "B032");
        game.public.players[0].played_cards.push("B032".to_owned());
        game.public.active_player = 0;
        game.public.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        // The test contract's setup pins both goods ("food": 0): the default
        // start supply already carries food, so zero it for exact deltas.
        game.public.players[0].supply.set(Good::Food, 0);
        game.public.players[0].supply.set(Good::Grain, grain);
        game
    }

    /// The `FreeAction::CardAnytime` move for one B032 tier (the Anytime
    /// effect sits at index 1, after the prerequisite).
    fn kettle_action(effect_index: u8, tier: KettleTier) -> FreeAction {
        FreeAction::CardAnytime {
            card_id: "B032".to_owned(),
            effect_index,
            payload: AnytimePayload::KettleTier(tier),
        }
    }

    fn kettle_tiers_of(actions: &[FreeAction]) -> Vec<KettleTier> {
        actions
            .iter()
            .filter_map(|action| match action {
                FreeAction::CardAnytime {
                    card_id,
                    payload: AnytimePayload::KettleTier(tier),
                    ..
                } if card_id == "B032" => Some(*tier),
                _ => None,
            })
            .collect()
    }

    /// The definition keeps the printed cost/points, the 小麦畑1
    /// prerequisite, and the V10 anytime vocabulary for the three-tier
    /// exchange.
    #[test]
    fn b032_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, "B032");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Clay, 1)]);
        assert_eq!(definition.points, 0);
        assert_eq!(
            definition.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        let mut prerequisites = definition.effects.iter().filter_map(|effect| match effect {
            CardEffect::Prerequisite { rule } => Some(rule),
            _ => None,
        });
        assert!(matches!(
            prerequisites.next(),
            Some(CardRequirement::MinimumFieldsWithCrop {
                crop: Crop::Grain,
                number: 1
            })
        ));
        assert!(prerequisites.next().is_none(), "no other prerequisites");
        let Some(CardEffect::Anytime(spec)) = definition.effects.last() else {
            panic!("B032 must declare an anytime effect");
        };
        assert_eq!(spec.frequency, crate::cards::AnytimeFrequency::Unlimited);
        assert_eq!(
            spec.commit_boundary,
            crate::cards::CommitBoundary::ReversibleUntilBarrier
        );
        assert!(!spec.triggers_downstream);
        assert!(matches!(
            spec.action,
            crate::cards::AnytimeActionKind::KettleGrainExchange
        ));
    }

    /// build.rs collects src/cards/per_card/*.rs automatically; the card must
    /// reach the deal pool through all_per_card_definitions().
    #[test]
    fn b032_is_collected_by_the_generated_per_card_registration() {
        assert!(all_per_card_definitions()
            .iter()
            .any(|card| card.id == "B032"));
    }

    /// The spec declares the `any_active_window` normalization: both own-turn
    /// windows plus the two harvest sub-windows, and nothing else (the A071
    /// declaration shape; the engine only opens the own-turn windows until
    /// Issue #2636 lands).
    #[test]
    fn b032_declares_the_own_turn_and_harvest_windows() {
        let definition = card_definition();
        let Some(CardEffect::Anytime(spec)) = definition.effects.last() else {
            panic!("B032 must declare an anytime effect");
        };
        let accepts = |window: ActionWindow| {
            spec.allowed_windows
                .iter()
                .any(|kind| window.matches_spec(*kind))
        };
        assert!(accepts(ActionWindow::OwnTurnBeforeWork));
        assert!(accepts(ActionWindow::OwnTurnAfterWork));
        assert!(accepts(ActionWindow::HarvestFeeding { player: 0 }));
        assert!(accepts(ActionWindow::HarvestBeforeBreeding { player: 0 }));
        assert!(!accepts(ActionWindow::RoundStartAfterSetup));
        assert!(!accepts(ActionWindow::Closed));
    }

    /// Spec contract case B032-exchange-1: 1 grain → 3 food + 0 bonus points.
    #[test]
    fn b032_exchange_one_grain_gains_three_food() {
        let mut game = game_with_b032(1);
        let legal = game.legal_anytime_actions(0);
        assert_eq!(kettle_tiers_of(&legal), vec![KettleTier::OneGrain]);
        assert!(legal.contains(&kettle_action(1, KettleTier::OneGrain)));
        game.apply_free(0, kettle_action(1, KettleTier::OneGrain))
            .expect("1-grain exchange should succeed");
        let player = &game.public.players[0];
        assert_eq!(player.supply.get(Good::Grain), 0, "grain is paid");
        assert_eq!(player.supply.get(Good::Food), 3);
        assert_eq!(player.bonus_points, 0, "the 1-grain tier has no bonus");
    }

    /// Spec contract case B032-exchange-3: 3 grain → 4 food + 1 bonus point.
    #[test]
    fn b032_exchange_three_grain_gains_four_food_and_one_point() {
        let mut game = game_with_b032(3);
        let legal = game.legal_anytime_actions(0);
        assert_eq!(
            kettle_tiers_of(&legal),
            vec![KettleTier::OneGrain, KettleTier::ThreeGrain]
        );
        game.apply_free(0, kettle_action(1, KettleTier::ThreeGrain))
            .expect("3-grain exchange should succeed");
        let player = &game.public.players[0];
        assert_eq!(player.supply.get(Good::Grain), 0, "grain is paid");
        assert_eq!(player.supply.get(Good::Food), 4);
        assert_eq!(player.bonus_points, 1, "the 3-grain tier grants 1 point");
    }

    /// Spec contract case B032-exchange-5: 5 grain → 5 food + 2 bonus points.
    #[test]
    fn b032_exchange_five_grain_gains_five_food_and_two_points() {
        let mut game = game_with_b032(5);
        let legal = game.legal_anytime_actions(0);
        assert_eq!(
            kettle_tiers_of(&legal),
            vec![
                KettleTier::OneGrain,
                KettleTier::ThreeGrain,
                KettleTier::FiveGrain
            ]
        );
        game.apply_free(0, kettle_action(1, KettleTier::FiveGrain))
            .expect("5-grain exchange should succeed");
        let player = &game.public.players[0];
        assert_eq!(player.supply.get(Good::Grain), 0, "grain is paid");
        assert_eq!(player.supply.get(Good::Food), 5);
        assert_eq!(player.bonus_points, 2, "the 5-grain tier grants 2 points");
    }

    /// Intermediate amounts are not exchange rates: with 2 grain in stock
    /// only the 1-grain tier is legal, choosing the 3-grain tier is rejected
    /// with the full transactional rollback, and the printed tier table is
    /// the only source of rates.
    #[test]
    fn b032_rejects_tiers_without_enough_grain() {
        let mut game = game_with_b032(2);
        // Only the affordable tier is enumerated.
        assert_eq!(
            kettle_tiers_of(&game.legal_anytime_actions(0)),
            vec![KettleTier::OneGrain]
        );
        // Directly requesting an unaffordable tier fails and changes nothing.
        assert!(game
            .apply_free(0, kettle_action(1, KettleTier::ThreeGrain))
            .is_err());
        let player = &game.public.players[0];
        assert_eq!(
            player.supply.get(Good::Grain),
            2,
            "failed exchange is rolled back"
        );
        assert_eq!(player.supply.get(Good::Food), 0);
        assert_eq!(player.bonus_points, 0);
        // The tier table itself stays the printed one.
        assert_eq!(kettle_tier_spec(KettleTier::OneGrain), (1, 3, 0));
        assert_eq!(kettle_tier_spec(KettleTier::ThreeGrain), (3, 4, 1));
        assert_eq!(kettle_tier_spec(KettleTier::FiveGrain), (5, 5, 2));
    }

    /// 「いつでも」 has no printed use limit: two 1-grain exchanges in the
    /// same window are both legal (frequency Unlimited), and the accumulated
    /// bonus points add up.
    #[test]
    fn b032_exchange_repeats_within_the_window() {
        let mut game = game_with_b032(7);
        game.apply_free(0, kettle_action(1, KettleTier::ThreeGrain))
            .expect("first exchange should succeed");
        // Still enumerated after the first use (Unlimited, not once-per-X).
        assert!(!game.legal_anytime_actions(0).is_empty());
        game.apply_free(0, kettle_action(1, KettleTier::OneGrain))
            .expect("second exchange should succeed");
        game.apply_free(0, kettle_action(1, KettleTier::ThreeGrain))
            .expect("third exchange should succeed");
        let player = &game.public.players[0];
        assert_eq!(player.supply.get(Good::Grain), 0, "3 + 1 + 3 grain paid");
        assert_eq!(player.supply.get(Good::Food), 4 + 3 + 4);
        // Bonus points per exchange, taken from the tier table: 1 + 0 + 1.
        // The tier table counts in u32; `Player::bonus_points` is i32
        // (mirroring the `outcome.bonus_points as i32` accumulation in
        // `src/engine/anytime.rs`).
        assert_eq!(
            player.bonus_points,
            i32::from(kettle_tier_spec(KettleTier::ThreeGrain).2)
                + i32::from(kettle_tier_spec(KettleTier::OneGrain).2)
                + i32::from(kettle_tier_spec(KettleTier::ThreeGrain).2)
        );
    }

    /// The exchange is rejected on another player's turn (the printed
    /// 「いつでも」 stays inside the owner's legal action windows; U2 keeps
    /// out-of-turn interrupts out of V10).
    #[test]
    fn b032_is_rejected_outside_the_own_turn_window() {
        let mut game = game_with_b032(3);
        game.public.active_player = 1;
        assert!(game.legal_anytime_actions(0).is_empty());
        assert!(game
            .apply_free(0, kettle_action(1, KettleTier::ThreeGrain))
            .is_err());
        let player = &game.public.players[0];
        assert_eq!(player.supply.get(Good::Grain), 3, "state unchanged");
        assert_eq!(player.supply.get(Good::Food), 0);
        assert_eq!(player.bonus_points, 0);
    }

    /// The printed 小麦畑1 prerequisite: at least one field currently growing
    /// grain (the C014 藁屋根 reading); a vegetable field does not satisfy it.
    #[test]
    fn b032_prerequisite_requires_a_grain_field() {
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let card = set.definition("B032").unwrap();
        let mut player = crate::model::Player::new(0, 3);
        assert!(
            !prerequisites_met(&set, card, &player, 1),
            "no field at all fails 小麦畑1"
        );
        player.farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        assert!(
            !prerequisites_met(&set, card, &player, 1),
            "a vegetable field is not a grain field"
        );
        player.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        assert!(
            prerequisites_met(&set, card, &player, 1),
            "one growing grain field satisfies 小麦畑1"
        );
    }

    /// The printed cost is 1 clay and the card is playable when both the
    /// prerequisite and the cost are met (and unplayable otherwise).
    #[test]
    fn b032_play_cost_is_one_clay() {
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let card = set.definition("B032").unwrap();
        let mut player = crate::model::Player::new(0, 3);
        player.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        player.supply.set(Good::Clay, 1);
        assert!(can_play(&set, card, &player, 1, 0), "1 clay pays the cost");
        player.supply.set(Good::Clay, 0);
        assert!(
            !can_play(&set, card, &player, 1, 0),
            "without clay the play is illegal"
        );
    }

    /// Engine production path (the B018 harness shape): fixed hands per seat,
    /// B032 played from seat 0's hand through the Meeting Place action
    /// (paying the printed 1 clay), then one 3-grain exchange in the next
    /// own-turn window before work converts 3 grain into 4 food + 1 bonus
    /// point.
    #[test]
    fn b032_production_play_then_exchange() {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition("B032").is_some(),
            "B032 joins the pool through the per-card collection"
        );
        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "B032")
            .map(|card| card.id.clone())
            .collect();
        minors.sort();
        let mut occupations: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation)
            .map(|card| card.id.clone())
            .collect();
        occupations.sort();
        let mut hands = vec![Vec::new(); 2];
        hands[0].push("B032".to_owned());
        hands[0].extend(minors.iter().take(6).cloned());
        hands[0].extend(occupations.iter().take(7).cloned());
        hands[1].extend(minors.iter().skip(6).take(7).cloned());
        hands[1].extend(occupations.iter().skip(7).take(7).cloned());
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 32,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .expect("game setup");

        // The printed prerequisite 小麦畑1: one field growing grain.
        game.public.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        game.public.players[0].supply.set(Good::Clay, 1);
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "B032".to_owned(),
            },
        })
        .expect("playing B032 should succeed");
        {
            let owner = &game.public.players[0];
            assert_eq!(
                owner.supply.get(Good::Clay),
                0,
                "the printed 1 clay is paid"
            );
            assert!(owner.played_cards.iter().any(|id| id == "B032"));
        }

        // Actions alternate: seat 1 takes a neutral day-laborer placement so
        // the turn comes back to the owner (the A074 production shape).
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("seat 1 day laborer should succeed");
        assert_eq!(game.public.active_player, 0);
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnBeforeWork
        );

        game.public.players[0].supply.set(Good::Food, 0);
        game.public.players[0].supply.set(Good::Grain, 3);
        game.apply_free(0, kettle_action(1, KettleTier::ThreeGrain))
            .expect("the 3-grain exchange should succeed");
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.get(Good::Grain), 0);
        assert_eq!(owner.supply.get(Good::Food), 4);
        assert_eq!(owner.bonus_points, 1, "the 3-grain tier grants 1 point");
    }
}
