// D050 対外援助 (Foreign Aid) - per-card definition (Issue #3089, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PassiveRule, PostPlayDestination,
    RoundFilter,
};
use crate::model::Good;

/// Returns the CardDefinition for D050 対外援助 (Foreign Aid).
///
/// Minor improvement, no cost, 0 printed points. Printed text (ledger
/// `card_text`, the authoritative transcription, in our own words): playable
/// only in round 11 or earlier; on play immediately gain 6 food; in exchange
/// the owner cannot use the action spaces of rounds 12 to 14 until the end
/// of the game (base spaces and the round 1-11 spaces stay usable).
///
/// The play window is the existing `CardRequirement::RoundIn` over rounds
/// 1..=11 and the immediate gain is `CardEffect::OnPlayGain`. The
/// round-space prohibition had no vocabulary (spec
/// `data/bga-card-specs/D050.json` listed it as unresolved), so this card
/// adds the tail variant `PassiveRule::ForbidActionSpacesRevealedInRounds`,
/// read live from the played area by the engine's space gates
/// (`Game::round_action_space_forbidden` in src/engine.rs) — the B151/C129
/// pattern, with no new `Player` state. The forbidden spaces are exactly
/// the round cards revealed in rounds 12-14 (stage 5 and 6).
///
/// Reached through the build.rs per-card collector: `verified_band_a_cards`
/// appends every non-C per-card definition, so the default registry
/// registers D050 exactly once and `card_set_for_game` deals it. The spec
/// JSON and ledger status stay untouched in this wave-1a slice, as with the
/// neighbouring per-card files.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D050".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::RoundIn(RoundFilter::range(1, 11)),
            },
            CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 6,
            },
            CardEffect::Passive {
                rule: PassiveRule::ForbidActionSpacesRevealedInRounds(RoundFilter::range(12, 14)),
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, play, CardEffect, CardKind, CardRequirement,
        CardSet, PassiveRule, PostPlayDestination, RoundFilter,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Player, RoundCard, Space};

    const ID: &str = "D050";

    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D050.json"
    ));

    fn set_with_d050() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    fn game_with_d050_in_hand() -> Game {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition(ID).is_some(),
            "D050 must be registered in the default deal pool"
        );
        let mut hands = vec![Vec::new(); 2];
        hands[0].push(ID.to_owned());
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut available = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != ID);
            for hand in &mut hands {
                let count = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(
                    available
                        .by_ref()
                        .take(7 - count)
                        .map(|card| card.id.clone()),
                );
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3089,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .unwrap()
    }

    #[test]
    fn d050_definition_matches_the_printed_card() {
        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("D050 contract JSON");
        assert_eq!(contract["cases"][0]["id"], "D050-cost-prereq");
        assert_eq!(contract["cases"][0]["expected"]["can_play"], true);

        let definition = card_definition();
        assert_eq!(definition.id, "D050");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert!(definition.cost.is_empty(), "no printed cost");
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                // 「ラウンド11以前に出す」: rounds 1..=11 only.
                CardEffect::Prerequisite {
                    rule: CardRequirement::RoundIn(RoundFilter::range(1, 11)),
                },
                // 「出したとき、すぐに食料6を得る」.
                CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 6,
                },
                // 「ラウンド12から14のアクションスペースを使用できない」.
                CardEffect::Passive {
                    rule: PassiveRule::ForbidActionSpacesRevealedInRounds(RoundFilter::range(
                        12, 14,
                    )),
                },
            ]
        );
    }

    #[test]
    fn d050_is_collected_exactly_once_and_dealt_at_every_player_count() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == ID)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());

        let registry = crate::registry::build_default_registry().expect("default registry");
        let card = registry
            .get_by_external(ID)
            .expect("D050 must stay catalogued in the default registry");
        assert_eq!(
            card.to_card_definition(),
            card_definition(),
            "registry projection keeps the printed definition"
        );
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(ID).is_some(),
                "D050 is dealt at {players} players"
            );
        }
    }

    #[test]
    fn d050_legacy_play_gains_six_food_through_round_11_only() {
        let set = set_with_d050();
        for round in [1_u8, 11] {
            let mut player = Player::new(0, 0);
            player.supply.food = 2;
            let mut hand = vec![ID.to_owned()];
            play(
                &set,
                &mut hand,
                &mut player,
                ID,
                CardKind::MinorImprovement,
                round,
                0,
            )
            .unwrap_or_else(|err| panic!("round {round} play must succeed: {err}"));
            assert_eq!(player.supply.food, 8, "2 in stock + printed 6");
            assert_eq!(player.played_cards, vec![ID]);
            assert!(hand.is_empty());
        }

        let mut player = Player::new(0, 0);
        player.supply.food = 2;
        let before = player.clone();
        let mut hand = vec![ID.to_owned()];
        assert!(
            play(
                &set,
                &mut hand,
                &mut player,
                ID,
                CardKind::MinorImprovement,
                12,
                0,
            )
            .is_err(),
            "round 12 is past the printed play window"
        );
        assert_eq!(hand, vec![ID.to_owned()], "the card stays in hand");
        assert_eq!(player, before, "nothing changes on a refused play");
    }

    #[test]
    fn d050_live_play_at_the_meeting_place_gains_six_food() {
        let mut game = game_with_d050_in_hand();
        let before = game.public.players[0].supply.food;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: ID.to_owned(),
            },
        })
        .expect("playing D050 in round 1 must succeed");
        assert!(game.public.players[0].played_cards.iter().any(|id| id == ID));
        assert_eq!(
            game.public.players[0].supply.food,
            before + 6,
            "the printed immediate gain lands on the live dispatch path"
        );
        assert!(!game.cards.hands[0].iter().any(|id| id == ID));
    }

    #[test]
    fn d050_live_play_in_round_12_is_rejected() {
        let mut game = game_with_d050_in_hand();
        game.public.round = 12;
        let before = game.public.players[0].supply.food;
        let result = game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: ID.to_owned(),
            },
        });
        assert!(result.is_err(), "round 12 play must be rejected");
        assert!(game.public.players[0].played_cards.is_empty());
        assert_eq!(game.public.players[0].supply.food, before);
        assert!(game.cards.hands[0].iter().any(|id| id == ID));
    }

    #[test]
    fn d050_forbids_only_the_round_12_to_14_spaces_for_its_owner() {
        let mut game = game_with_d050_in_hand();
        game.public.players[0].played_cards.push(ID.to_owned());
        // RoundCard::ALL is ordered by reveal round: index + 1 is the round
        // whose start reveals that card, so the last three entries are the
        // round 12/13 (stage 5) and round 14 (stage 6) spaces.
        game.public.revealed = RoundCard::ALL.to_vec();
        game.public.round = 14;
        game.public.active_player = 0;
        game.public.used.clear();

        let forbidden = [
            Space::FamilyGrowthNoRoom,
            Space::Cultivation,
            Space::FarmRedevelopment,
        ];
        let available = game.available_spaces();
        let legal = game.legal_spaces();
        for space in forbidden {
            assert!(
                !available.contains(&space),
                "owner: {space:?} must not be structurally available"
            );
            assert!(!legal.contains(&space), "owner: {space:?} must not be a legal placement");
            assert!(
                !game.passive_shared_space_allowed(0, space),
                "owner: sharing must not reopen {space:?}"
            );
        }
        // Base spaces and the round 11 space stay open to the owner.
        for space in [Space::Forest, Space::EasternQuarry, Space::SheepMarket] {
            assert!(available.contains(&space), "owner: {space:?} stays available");
            assert!(legal.contains(&space), "owner: {space:?} stays legal");
        }

        // The same state with seat 1 active is untouched: the prohibition
        // belongs to the D050 owner only.
        let mut opponent_game = game.clone();
        opponent_game.public.active_player = 1;
        for space in forbidden {
            assert!(
                opponent_game.available_spaces().contains(&space),
                "opponent: {space:?} stays available"
            );
        }

        // And the apply gate rejects the owner's placement outright.
        let result = game.apply(Action {
            space: Space::Cultivation,
            detail: Detail::Cultivate {
                plow: Some(1),
                plantings: vec![],
            },
        });
        assert!(result.is_err(), "owner cannot place on Cultivation");
    }
}
