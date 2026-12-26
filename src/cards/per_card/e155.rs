// E155 Visionary (Issue #3737) - per-card definition.
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, PassiveRule, PostPlayDestination, RoundFilter,
};
use crate::model::{Animal, Good, PublicState};

/// Returns the CardDefinition for E155 (Visionary occupation, 0 points).
///
/// If played in round 4 or earlier, gain 1 stone, 1 vegetable and 2 boar.
/// While in play, the owner cannot grow their family until round 11,
/// unless every other player has already grown their family.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E155".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayGainInRounds {
                rounds: RoundFilter::range(1, 4),
                goods: vec![(Good::Stone, 1), (Good::Vegetable, 1)],
                points: 0,
            },
            CardEffect::OnPlayGainAnimal {
                animal: Animal::Boar,
                amount: 2,
            },
            CardEffect::Passive {
                rule: PassiveRule::BlockedFamilyGrowthUntilRound11 { until_round: 10 },
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// Live escape/blocked predicate for the played-area passive, read by the
/// engine space gates (`Game::e155_family_growth_blocked`).
/// Blocked when the owner has E155 in play, current round <= until_round,
/// and some other player has not yet grown (family <= 2).
pub fn family_growth_blocked(
    set: &crate::cards::CardSet,
    public: &PublicState,
    player: usize,
) -> bool {
    let Some(me) = public.players.get(player) else {
        return false;
    };
    if !me.played_cards.iter().any(|id| id == "E155") {
        return false;
    }
    let until = me
        .played_cards
        .iter()
        .filter_map(|id| set.definition(id))
        .find_map(|c| {
            c.effects.iter().find_map(|e| match e {
                CardEffect::Passive {
                    rule: PassiveRule::BlockedFamilyGrowthUntilRound11 { until_round },
                } => Some(*until_round),
                _ => None,
            })
        });
    let Some(until) = until else {
        return false;
    };
    if public.round > until {
        return false;
    }
    public
        .players
        .iter()
        .enumerate()
        .any(|(i, p)| i != player && p.family <= 2)
}

#[cfg(test)]
mod tests {
    use super::{card_definition, family_growth_blocked};
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardEffect, CardKind, PassiveRule,
        PostPlayDestination, RoundFilter,
    };
    use crate::engine::Action;
    use crate::model::{Config, Game, Good, RoundCard, Space};

    const ID: &str = "E155";

    #[test]
    fn e155_definition_matches_printed_card() {
        let d = card_definition();
        assert_eq!(d.id, ID);
        assert_eq!(d.kind, CardKind::Occupation);
        assert!(d.cost.is_empty());
        assert_eq!(d.points, 0);
        assert_eq!(d.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            d.effects,
            vec![
                CardEffect::OnPlayGainInRounds {
                    rounds: RoundFilter::range(1, 4),
                    goods: vec![(Good::Stone, 1), (Good::Vegetable, 1)],
                    points: 0,
                },
                CardEffect::OnPlayGainAnimal {
                    animal: crate::model::Animal::Boar,
                    amount: 2,
                },
                CardEffect::Passive {
                    rule: PassiveRule::BlockedFamilyGrowthUntilRound11 { until_round: 10 },
                },
            ]
        );
    }

    #[test]
    fn e155_collected_once_and_dealt() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|c| c.id == ID)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());
        for players in 2..=4 {
            assert!(
                crate::cards::card_set_for_game(players, true)
                    .definition(ID)
                    .is_some(),
                "dealt at {players}"
            );
        }
    }

    fn game_with_e155(round: u8, other_family: u8) -> Game {
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 3737,
                ..Config::default()
            },
            card_set_for_game(2, true),
        )
        .expect("game");
        // Move E155 into player 0's played area from wherever the deal put it.
        if !game.public.players[0].played_cards.iter().any(|id| id == ID) {
            if let Some(index) = game.cards.undealt.iter().position(|id| id == ID) {
                let id = game.cards.undealt.remove(index);
                game.public.players[0].played_cards.push(id);
            } else {
                let mut moved = None;
                for hand in &mut game.cards.hands {
                    if let Some(index) = hand.iter().position(|id| id == ID) {
                        moved = Some(hand.remove(index));
                        break;
                    }
                }
                let id = moved.expect("E155 must be present in the scenario card partition");
                game.public.players[0].played_cards.push(id);
            }
        }
        // Reveal the Basic Wish card (and pad earlier rounds) so the
        // growth space is on the board, then place the game in target round.
        let index = game
            .hidden_round_deck
            .iter()
            .position(|c| *c == RoundCard::FamilyGrowthWithRoom)
            .expect("FamilyGrowthWithRoom in round deck");
        let card = game.hidden_round_deck.remove(index);
        game.public.revealed.push(card);
        while game.public.revealed.len() < usize::from(round) {
            let card = game.hidden_round_deck.pop().expect("round deck");
            game.public.revealed.push(card);
        }
        game.public.round = round;
        game.public.start_player = 0;
        game.public.active_player = 0;
        game.public.players[1].family = other_family;
        // Room for a third family member: housing capacity must exceed
        // the current family size (2) for FamilyGrowthWithRoom to be legal.
        for cell in game.public.players[0].farm.iter_mut().skip(1).take(3) {
            cell.tile = crate::model::Tile::Room;
        }
        game
    }

    #[test]
    fn e155_on_play_gain_rounds_1_to_4_only_via_live_play() {
        fn play_at(round: u8) -> (u32, u32, u32, bool) {
            let set = crate::cards::card_set_for_game(2, true);
            assert!(set.definition(ID).is_some());
            // from_hands requires exactly 7 occupations + 7 minor
            // improvements per seat; fill seat 1 likewise.
            let ids_of = |kind: CardKind, exclude: &str| -> Vec<String> {
                let mut ids: Vec<String> = set
                    .definitions
                    .iter()
                    .filter(|c| c.kind == kind && c.id != exclude)
                    .map(|c| c.id.clone())
                    .collect();
                ids.sort();
                ids
            };
            let mut occ = ids_of(CardKind::Occupation, ID);
            let mut minor = ids_of(CardKind::MinorImprovement, "");
            let mut hands = vec![Vec::new(); 2];
            hands[0].push(ID.to_owned());
            while hands[0]
                .iter()
                .filter(|id| {
                    set.definition(id)
                        .is_some_and(|c| c.kind == CardKind::Occupation)
                })
                .count()
                < 7
            {
                hands[0].push(occ.pop().expect("enough occupations"));
            }
            while hands[0]
                .iter()
                .filter(|id| {
                    set.definition(id)
                        .is_some_and(|c| c.kind == CardKind::MinorImprovement)
                })
                .count()
                < 7
            {
                hands[0].push(minor.pop().expect("enough minor improvements"));
            }
            while hands[1].len() < 14 {
                if hands[1]
                    .iter()
                    .filter(|id| {
                        set.definition(id)
                            .is_some_and(|c| c.kind == CardKind::Occupation)
                    })
                    .count()
                    < 7
                {
                    hands[1].push(occ.pop().expect("enough occupations"));
                } else {
                    hands[1].push(minor.pop().expect("enough minor improvements"));
                }
            }
            let mut game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 2,
                    seed: 3737,
                    ..Config::default()
                },
                set,
                hands,
                0,
            )
            .expect("game");
            game.public.round = round;
            // Housing for the two boars: one empty unfenced stable plus
            // the pet slot would keep only one, so build a fenced
            // two-cell pasture (capacity 2) like E053's fixture.
            {
                let owner = &mut game.public.players[0];
                owner.farm[1].tile = crate::model::Tile::Pasture { id: 0 };
                owner.farm[2].tile = crate::model::Tile::Pasture { id: 0 };
                owner.pastures.push(crate::model::Pasture {
                    id: 0,
                    cells: vec![1, 2],
                    animal: None,
                    quantity: 0,
                });
                owner.fences.extend(crate::model::pasture_border(&[1, 2]));
            }
            let before = (
                game.public.players[0].supply.stone,
                game.public.players[0].supply.vegetable,
                game.public.players[0].animal_count(crate::model::Animal::Boar),
            );
            let r = game.apply(Action {
                space: Space::Lessons,
                detail: crate::engine::Detail::PlayOccupation {
                    card_id: ID.to_owned(),
                },
            });
            let after = (
                game.public.players[0].supply.stone,
                game.public.players[0].supply.vegetable,
                game.public.players[0].animal_count(crate::model::Animal::Boar),
            );
            (
                after.0 - before.0,
                after.1 - before.1,
                after.2 - before.2,
                r.is_ok(),
            )
        }
        assert_eq!(play_at(1), (1, 1, 2, true));
        assert_eq!(play_at(4), (1, 1, 2, true));
        assert_eq!(play_at(5), (0, 0, 0, true));
    }

    #[test]
    fn e155_blocked_until_round11_unless_all_others_grew() {
        let g = game_with_e155(6, 2);
        assert!(family_growth_blocked(&g.card_set, &g.public, 0));
        assert!(!g.legal_spaces().contains(&Space::FamilyGrowthWithRoom));
        assert!(!g.available_spaces().contains(&Space::FamilyGrowthWithRoom));
        let g2 = game_with_e155(6, 3);
        assert!(!family_growth_blocked(&g2.card_set, &g2.public, 0));
        let g3 = game_with_e155(11, 2);
        assert!(!family_growth_blocked(&g3.card_set, &g3.public, 0));
    }

    #[test]
    fn e155_apply_rejected_while_blocked_and_allowed_after_escape() {
        let mut g = game_with_e155(6, 2);
        g.public.active_player = 0;
        let r = g.apply(Action {
            space: Space::FamilyGrowthWithRoom,
            detail: crate::engine::Detail::None,
        });
        assert!(r.is_err(), "blocked growth must be rejected: {r:?}");
        g.public.players[1].family = 3;
        let r2 = g.apply(Action {
            space: Space::FamilyGrowthWithRoom,
            detail: crate::engine::Detail::None,
        });
        assert!(r2.is_ok(), "escaped growth must succeed: {r2:?}");
    }
}