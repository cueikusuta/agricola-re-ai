// C165 獲物捕り (Game Catcher) - per-card definition (Issue #3497).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (ledger C165 `card_text`, cross-checked against the BGA wiki
// page ?p=2924 updated 2024-10-10):
//   「このカードを出したとき、残りの収穫の数だけ食料を支払い、すぐに牛1と猪1を得る。」
// On play, pay 1 food per remaining harvest (harvest rounds R4/7/9/11/13/14,
// counted inclusively from the current round: 6 in R1..4 down to 1 in R14 work
// phase) and immediately gain 1 cattle and 1 wild boar. The payment is
// mandatory and comes on top of the normal occupation cost (BGA bug #200695,
// developer alexwjb, 2026-01-31, "Not a bug"; Unofficial Compendium v4.1).
//
// Cost: none on the card itself, 0 printed points, no prerequisite,
// post_play: played_area. Eligibility per spec: 4 players only (metadata).
// Spec: data/bga-card-specs/C165.json (review.status needs_resolution,
// pending V02 remaining_harvests vocabulary and V08 on-play cost gate).
//
// Mechanism: `CardEffect::OnPlayImmediateAction` with
// `ImmediateOnPlayKind::C165GameCatcher`, resolved by
// `on_play_immediate_batch_ops::apply_c165_game_catcher`; the card-specific
// play-legality gate in `cards/play_cost::projected_card_supply` checks that
// the owner can pay `remaining_harvests(round)` food after the occupation
// cost. `on_play_immediate_ops::apply_game_catcher_on_play` provides the
// atomic supply-level payment API. Forced-play removal when a card such as
// A003 Paper Knife plays this occupation without enough food remains an
// engine-level gap recorded in the spec's `unresolved_fields`.
//
// Registration: build.rs collects this file into `all_per_card_definitions()`,
// which `verified_band_c_cards()` chains, so C165 reaches the default registry
// once and no duplicate remains in `src/cards/band_c.rs`.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};

/// Returns the CardDefinition for C165 獲物捕り (Game Catcher).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C165".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OnPlayImmediateAction {
            kind: crate::on_play_immediate_batch_ops::ImmediateOnPlayKind::C165GameCatcher,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, play, verified_band_c_cards,
        CardEffect, CardKind, CardSet, PostPlayDestination,
    };
    use crate::model::{Animal, Good, Pasture, Player};
    use crate::on_play_immediate_batch_ops::{
        apply_c165_game_catcher, remaining_harvests, resolve_immediate_on_play, ImmediateOnPlayKind,
    };
    use crate::on_play_immediate_ops::{
        apply_game_catcher_on_play, evaluate_game_catcher_cost, GameCatcherPlayError,
    };

    const CARD: &str = "C165";

    fn set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    // Two single-cell pastures give the 1 cattle + 1 boar two legal homes so
    // the test observes both animals instead of losing one to the pet/overflow
    // fallback on an empty farmyard.
    fn player_with_food(food: u32) -> Player {
        let mut player = Player::new(0, 0);
        player.supply.set(Good::Food, food);
        player.pastures = vec![
            Pasture {
                id: 0,
                cells: vec![0],
                animal: None,
                quantity: 0,
            },
            Pasture {
                id: 1,
                cells: vec![1],
                animal: None,
                quantity: 0,
            },
        ];
        player
    }

    #[test]
    fn c165_definition_matches_ledger_and_is_auto_collected_once() {
        let def = card_definition();
        assert_eq!(def.id, CARD);
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.cost.is_empty());
        assert_eq!(def.points, 0);
        assert!(def.use_limit.is_none());
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            def.effects,
            vec![CardEffect::OnPlayImmediateAction {
                kind: ImmediateOnPlayKind::C165GameCatcher,
            }]
        );

        let per_card: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|card| card.id == CARD)
            .collect();
        assert_eq!(per_card, vec![card_definition()]);
        assert_eq!(
            verified_band_c_cards()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        assert_eq!(card_set_for_game(4, true).definition(CARD), Some(&def));
    }

    #[test]
    fn c165_pays_remaining_harvests_food_and_gains_cattle_and_boar() {
        // Harvest rounds R4/7/9/11/13/14 (6 remaining harvests in R1..4 down
        // to 1 in the R14 work phase), plus the R1 check.
        for (round, expected_cost) in [(1, 6), (4, 6), (7, 5), (9, 4), (11, 3), (13, 2), (14, 1)] {
            assert_eq!(remaining_harvests(round), expected_cost);
            assert_eq!(
                evaluate_game_catcher_cost(round, 0),
                Ok((expected_cost, expected_cost))
            );

            let set = set();
            let mut player = player_with_food(expected_cost + 1);
            let mut hand = vec![CARD.to_owned()];
            play(
                &set,
                &mut hand,
                &mut player,
                CARD,
                CardKind::Occupation,
                round,
                0,
            )
            .unwrap_or_else(|err| panic!("C165 play in round {round} failed: {err}"));

            assert!(hand.is_empty(), "round {round}");
            assert!(player.played_cards.contains(&CARD.to_owned()));
            assert_eq!(
                player.supply.get(Good::Food),
                1,
                "round {round} must pay exactly {expected_cost} food"
            );
            assert_eq!(player.animal_count(Animal::Cattle), 1, "round {round}");
            assert_eq!(player.animal_count(Animal::Boar), 1, "round {round}");
            assert_eq!(player.animal_count(Animal::Sheep), 0, "round {round}");
        }
    }

    #[test]
    fn c165_payment_stacks_with_normal_occupation_cost() {
        let set = set();
        // Round 13 -> 2 remaining harvests; extra_food 1 is a normal
        // occupation cost, so the total mandatory food is 3 (BGA bug #200695).
        let mut player = player_with_food(4);
        let mut hand = vec![CARD.to_owned()];
        play(
            &set,
            &mut hand,
            &mut player,
            CARD,
            CardKind::Occupation,
            13,
            1,
        )
        .expect("C165 with 4 food covers 1 occupation + 2 remaining harvests");
        assert_eq!(player.supply.get(Good::Food), 1);
        assert_eq!(player.animal_count(Animal::Cattle), 1);
        assert_eq!(player.animal_count(Animal::Boar), 1);
    }

    #[test]
    fn c165_insufficient_food_is_rejected() {
        let set = set();
        let mut player = player_with_food(5);
        let baseline = player.clone();
        let mut hand = vec![CARD.to_owned()];

        assert!(!can_play(&set, &card_definition(), &player, 4, 0));
        assert!(play(
            &set,
            &mut hand,
            &mut player,
            CARD,
            CardKind::Occupation,
            4,
            0,
        )
        .is_err());
        assert_eq!(player.supply.get(Good::Food), 5);
        assert_eq!(player.animal_count(Animal::Cattle), 0);
        assert_eq!(player.animal_count(Animal::Boar), 0);
        assert_eq!(hand, vec![CARD.to_owned()]);
        assert!(player.played_cards.is_empty());

        // Mandatory food payment with an occupation cost also fails atomically:
        // 2 food covers neither 1 occupation cost + 2 remaining harvests.
        let mut poor = player_with_food(2);
        assert!(!can_play(&set, &card_definition(), &poor, 13, 1));
        assert!(play(
            &set,
            &mut vec![CARD.to_owned()],
            &mut poor,
            CARD,
            CardKind::Occupation,
            13,
            1,
        )
        .is_err());
        assert_eq!(poor.supply.get(Good::Food), 2);
        assert_eq!(
            apply_game_catcher_on_play(&mut poor.supply, 13, 1),
            Err(GameCatcherPlayError::InsufficientFood {
                required: 3,
                available: 2,
            })
        );
        assert_eq!(poor.supply.get(Good::Food), 2);

        // The card-specific effect entry points also refuse an unplayable C165.
        assert!(!apply_c165_game_catcher(&mut player, &set, 4).unwrap());
        assert!(resolve_immediate_on_play(
            &mut player,
            &set,
            None,
            4,
            ImmediateOnPlayKind::C165GameCatcher,
        )
        .is_err());
        assert_eq!(player, baseline);
    }
}
