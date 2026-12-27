// C156 装蹄師 (Hoof Caregiver) - per-card definition (Issue #3498).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed / ledger card text (docs/card-catalog-ae-preliminary.csv,
// data/bga-card-specs/C156.json):
//   「すぐに「牛市場」の累積スペースに共通のストックから牛1を加える。
//     その後、「牛市場」にある牛1につき小麦1と食料1を得る。」
// Immediately add 1 cattle from the common supply to the Cattle Market
// accumulation space, then gain 1 grain and 1 food per cattle there.
//
// Cost: none. Points: 0. Post-play: played_area.
// Eligibility: 4 players only (ledger eligible=2:no/3:no/4:yes, spec
// bga.eligibility, encoded as CardRequirement::MinimumPlayers(4)).
//
// Mechanism: CardEffect::OnPlayAddAnimalToSpaceAndGainPerSpaceAnimal, resolved
// in src/card_events/on_play.rs. The handler adds `add_amount` cattle to the
// Cattle Market accumulation entry, then grants `gain_grain` grain and
// `gain_food_per_animal` food per animal standing on that space, so both the
// newly added cattle and any pre-existing cattle count toward both rewards.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::{Animal, Space};

/// Returns the CardDefinition for C156 装蹄師 (Hoof Caregiver).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C156".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4),
            },
            CardEffect::OnPlayAddAnimalToSpaceAndGainPerSpaceAnimal {
                space: Space::CattleMarket,
                animal: Animal::Cattle,
                add_amount: 1,
                gain_grain: 1,
                gain_food_per_animal: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, verified_band_c_cards, CardEffect,
        CardKind, CardRequirement, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Animal, Config, Game, Good, Player, Space};
    use crate::registry::build_default_registry;

    const C156: &str = "C156";

    #[test]
    fn c156_definition_matches_card_text() {
        let definition = card_definition();
        assert_eq!(definition.id, C156);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "no occupation cost");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::OnPlayAddAnimalToSpaceAndGainPerSpaceAnimal {
                    space: Space::CattleMarket,
                    animal: Animal::Cattle,
                    add_amount: 1,
                    gain_grain: 1,
                    gain_food_per_animal: 1,
                },
            ]
        );
    }

    #[test]
    fn c156_is_collected_exactly_once_and_eligible_only_at_four_players() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == C156)
                .count(),
            1,
            "auto-collected by build.rs from src/cards/per_card/c156.rs"
        );
        assert_eq!(
            verified_band_c_cards()
                .iter()
                .filter(|card| card.id == C156)
                .count(),
            1,
            "chained into verified_band_c_cards exactly once"
        );
        let registry = build_default_registry().expect("default registry must build");
        assert!(
            registry.card_id(C156).is_some(),
            "present in the default registry"
        );
        assert!(
            card_set_for_game(4, true).definition(C156).is_some(),
            "dealt at 4 players"
        );
        assert!(
            card_set_for_game(2, true).definition(C156).is_none(),
            "not dealt at 2 players"
        );
        assert!(
            card_set_for_game(3, true).definition(C156).is_none(),
            "not dealt at 3 players"
        );

        // MinimumPlayers(4) is carried on the definition as the eligibility
        // marker; the engine gates eligibility through the deal pool.
        let set = card_set_for_game(4, true);
        let player = Player::new(0, 2);
        assert!(can_play(&set, &card_definition(), &player, 1, 0));
    }

    /// Seat C156 in seat 0's hand with fixed 7 occupations + 7 minors per seat.
    fn c156_game(initial_cattle: u32) -> Game {
        let set = card_set_for_game(4, true);
        assert!(
            set.definition(C156).is_some(),
            "C156 must be in the 4-player deal pool"
        );
        let mut hands: Vec<Vec<String>> = vec![vec![]; 4];
        hands[0].push(C156.to_owned());
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut deck: Vec<String> = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != C156)
                .map(|card| card.id.clone())
                .collect();
            deck.sort();
            let mut deck = deck.into_iter();
            for hand in hands.iter_mut() {
                let fixed = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(deck.by_ref().take(7 - fixed));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 4,
                seed: 3498,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .expect("C156 game setup");
        if initial_cattle > 0 {
            game.public
                .animal_accumulations
                .insert(Space::CattleMarket, initial_cattle);
        }
        game
    }

    fn play_c156(game: &mut Game) {
        let grain_before = game.public.players[0].supply.get(Good::Grain);
        let food_before = game.public.players[0].supply.get(Good::Food);
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: C156.to_owned(),
            },
        })
        .expect("playing C156 succeeds");
        assert!(
            game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == C156),
            "C156 entered the played zone"
        );
        let cattle_after = game
            .public
            .animal_accumulations
            .get(&Space::CattleMarket)
            .copied()
            .unwrap_or(0);
        assert_eq!(
            game.public.players[0].supply.get(Good::Grain) - grain_before,
            cattle_after,
            "1 grain per cattle on Cattle Market"
        );
        assert_eq!(
            game.public.players[0].supply.get(Good::Food) - food_before,
            cattle_after,
            "1 food per cattle on Cattle Market"
        );
        game.validate().expect("valid state after playing C156");
    }

    #[test]
    fn c156_adds_one_cattle_and_grants_one_grain_and_one_food_on_empty_market() {
        let mut game = c156_game(0);
        let grain_before = game.public.players[0].supply.get(Good::Grain);
        let food_before = game.public.players[0].supply.get(Good::Food);
        assert_eq!(
            game.public
                .animal_accumulations
                .get(&Space::CattleMarket)
                .copied()
                .unwrap_or(0),
            0
        );
        play_c156(&mut game);
        assert_eq!(
            game.public.animal_accumulations.get(&Space::CattleMarket),
            Some(&1),
            "1 cattle added from the common supply"
        );
        assert_eq!(
            game.public.players[0].supply.get(Good::Grain) - grain_before,
            1
        );
        assert_eq!(
            game.public.players[0].supply.get(Good::Food) - food_before,
            1
        );
    }

    #[test]
    fn c156_counts_pre_existing_and_newly_added_cattle_for_both_grain_and_food() {
        let mut game = c156_game(2);
        let grain_before = game.public.players[0].supply.get(Good::Grain);
        let food_before = game.public.players[0].supply.get(Good::Food);
        play_c156(&mut game);
        assert_eq!(
            game.public.animal_accumulations.get(&Space::CattleMarket),
            Some(&3),
            "1 cattle added on top of the 2 pre-existing cattle"
        );
        assert_eq!(
            game.public.players[0].supply.get(Good::Grain) - grain_before,
            3,
            "1 grain for each of the 3 cattle"
        );
        assert_eq!(
            game.public.players[0].supply.get(Good::Food) - food_before,
            3,
            "1 food for each of the 3 cattle"
        );
    }
}
