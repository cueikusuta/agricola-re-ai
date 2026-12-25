// E131 市場長 (Market Master) - per-card definition (Issue #3448).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Space;

/// Returns the CardDefinition for E131 市場長 (Market Master).
///
/// The ledger prints no occupation cost and zero points. Its effect is an
/// optional occupation play after the owner's final person of the round is
/// placed on Small Theater. The engine uses the existing after-worker
/// occupation-offer transport with an E131-specific additive food-1 branch;
/// the selected occupation's own printed/special costs remain payable.
/// MinimumPlayers(3) records the designer-confirmed 3+ eligibility, while the
/// two-player ruling remains unresolved and fails closed.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E131".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            },
            CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation {
                spaces: vec![Space::TravelingPlayers, Space::ResourceMarket],
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, CardDefinition, CardEffect, CardKind, CardRequirement, CardSet,
        PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, House, Space, Tile};
    use crate::pending::{PendingKind, PendingResolution, Transition};
    use crate::space_use_extra_action_ops::{is_e131_trigger_space, E131_OCCUPATION_FOOD_COST};

    const PAID_OCC: &str = "E131_SCEN_OCC_PAID";
    const FREE_OCC: &str = "E131_SCEN_OCC_FREE";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E131.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E131.json"
    ));

    fn scenario_occupation(id: &str) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.to_owned(),
            kind: CardKind::Occupation,
            // PAID_OCC proves that E131 adds food 1 instead of replacing the
            // occupation's printed individual cost.
            cost: if id == PAID_OCC {
                vec![(Good::Food, 1)]
            } else {
                vec![]
            },
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    fn scenario_minor(id: &str) -> CardDefinition {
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

    fn definition_for(id: &str) -> CardDefinition {
        if id == "E131" {
            card_definition()
        } else if id.starts_with("E131_SCEN_OCC_") {
            scenario_occupation(id)
        } else {
            scenario_minor(id)
        }
    }

    /// Synthetic cards keep the scenario independent of the real deal pool,
    /// while all IDs remain unique so the normal card-location invariant holds.
    fn e131_game(players: usize, seed: u64) -> Game {
        assert!(players == 3 || players == 4);
        let mut hands = vec![Vec::new(); players];
        for (seat, hand) in hands.iter_mut().enumerate() {
            for offset in 0..7 {
                let id = if seat == 0 {
                    match offset {
                        0 => "E131".to_owned(),
                        1 => FREE_OCC.to_owned(),
                        2 => PAID_OCC.to_owned(),
                        _ => format!("E131_SCEN_OCC_FILL_{offset}"),
                    }
                } else {
                    format!("E131_SCEN_OCC_{seat}_{offset}")
                };
                hand.push(id);
            }
        }
        for (seat, hand) in hands.iter_mut().enumerate() {
            for offset in 0..7 {
                hand.push(format!("E131_SCEN_MIN_{seat}_{offset}"));
            }
        }
        let mut definitions = Vec::new();
        for hand in &hands {
            for id in hand {
                definitions.push(definition_for(id));
            }
        }
        let set = CardSet { definitions };
        set.validate(players).expect("E131 scenario set validates");
        Game::with_cards_and_hands_with_start_player(
            Config {
                players,
                seed,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("E131 scenario game setup")
    }

    /// A history-focused scenario keeps the ordinary seven-card hands, but
    /// makes every occupation except the selected probe unavailable unless
    /// its printed test prerequisite is met. The optional transport is a
    /// test-only use of the existing free-occupation-play effect; it lets a
    /// real second AfterWorker pause play E131 during resume.
    fn history_game(players: usize, seed: u64, transport: bool) -> Game {
        let free_occ_effect = transport.then(|| CardEffect::AfterWorkerForestReturnToPlayFreeOcc {
            card_id: FREE_OCC.to_owned(),
            space: Space::TravelingPlayers,
            give_good: Good::Wood,
            give_amount: 2,
        });
        history_game_with_paid_space(players, seed, Space::Forest, free_occ_effect)
    }

    fn history_game_with_paid_space(
        players: usize,
        seed: u64,
        paid_space: Space,
        free_occ_effect: Option<CardEffect>,
    ) -> Game {
        history_game_with_paid_space_and_paid_effect(
            players,
            seed,
            paid_space,
            free_occ_effect,
            None,
        )
    }

    fn history_game_with_paid_space_and_paid_effect(
        players: usize,
        seed: u64,
        paid_space: Space,
        free_occ_effect: Option<CardEffect>,
        paid_effect: Option<CardEffect>,
    ) -> Game {
        let base = e131_game(players, seed);
        let hands = base.cards.hands.clone();
        let mut set = base.card_set.as_ref().card_set().clone();
        for card in &mut set.definitions {
            if card.kind != CardKind::Occupation || card.id == "E131" {
                continue;
            }
            let id = card.id.clone();
            card.cost.clear();
            card.effects = if id == PAID_OCC {
                let mut effects = paid_effect
                    .as_ref()
                    .map_or_else(Vec::new, |effect| vec![effect.clone()]);
                effects.push(CardEffect::Prerequisite {
                    rule: CardRequirement::WorkerOnSpace(paid_space),
                });
                effects
            } else if id == FREE_OCC {
                if let Some(effect) = free_occ_effect.clone() {
                    vec![effect]
                } else {
                    vec![CardEffect::Prerequisite {
                        rule: CardRequirement::WorkerOnSpace(Space::GrainUtilization),
                    }]
                }
            } else {
                vec![CardEffect::Prerequisite {
                    rule: CardRequirement::WorkerOnSpace(Space::GrainUtilization),
                }]
            };
        }
        Game::with_cards_and_hands_with_start_player(
            base.config.clone(),
            set,
            hands,
            base.public.start_player,
        )
        .expect("E131 history scenario setup")
    }

    fn chosen_order_game(seed: u64) -> Game {
        history_game_with_paid_space(
            4,
            seed,
            Space::Forest,
            Some(CardEffect::AfterWorkerGain {
                space: Space::TravelingPlayers,
                good: Good::Wood,
                amount: 1,
            }),
        )
    }

    fn ready_history_game(players: usize, seed: u64) -> Game {
        let mut game = history_game(players, seed, false);
        game.public.players[0].supply.food = 20;
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "E131".to_owned(),
            },
        })
        .expect("E131 can be played in the history scenario");
        assert!(!game.has_pending());
        game
    }

    fn give_played_card(game: &mut Game, player: usize, card_id: &str) {
        let points = game
            .card_set
            .definition(card_id)
            .map(|card| card.points)
            .unwrap_or(0);
        for hand in &mut game.cards.hands {
            if let Some(position) = hand.iter().position(|id| id == card_id) {
                hand.remove(position);
                break;
            }
        }
        if let Some(position) = game.cards.undealt.iter().position(|id| id == card_id) {
            game.cards.undealt.remove(position);
        }
        game.public.players[player]
            .played_cards
            .push(card_id.to_owned());
        game.public.players[player].card_points += points;
    }

    /// Play E131 through an ordinary Lessons action. This puts it in the
    /// owner's played area and consumes the owner's first worker, so the next
    /// owner placement is the second (last) worker in round 1.
    fn ready_game(players: usize, seed: u64) -> Game {
        let mut game = e131_game(players, seed);
        game.public.players[0].supply.food = 20;
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "E131".to_owned(),
            },
        })
        .expect("E131 can be played from the starting hand");
        assert!(!game.has_pending());
        game
    }

    fn apply_plain(game: &mut Game, space: Space, detail: Detail) {
        let available = game.available_spaces_for_resume();
        assert!(
            available.contains(&space),
            "setup space {space:?} unavailable: available={available:?}, used={:?}, revealed={:?}, pending={:?}, active={}",
            game.public.used,
            game.public.revealed,
            game.pending,
            game.public.active_player,
        );
        game.apply(Action { space, detail })
            .expect("plain setup worker action");
    }

    /// Advance the other seats to seat 0's second placement. Choose unused
    /// simple spaces so this also works after a history fixture has already
    /// used one of the usual setup spaces.
    fn advance_to_owner_second(game: &mut Game, players: usize) {
        for seat in 1..players {
            assert_eq!(game.public.active_player, seat);
            let available = game.available_spaces_for_resume();
            let space = [
                Space::Forest,
                Space::ClayPit,
                Space::ReedBank,
                Space::Fishing,
                Space::DayLaborer,
                Space::GrainSeeds,
            ]
            .into_iter()
            .find(|space| available.contains(space))
            .expect("an unused simple setup space");
            apply_plain(game, space, Detail::None);
        }
        assert_eq!(game.public.active_player, 0);
        assert_eq!(game.public.workers_placed[0], 1);
    }

    fn last_person_action(
        game: &mut Game,
        players: usize,
        space: Space,
        detail: Detail,
    ) -> Transition {
        advance_to_owner_second(game, players);
        let available = game.available_spaces();
        assert!(
            available.contains(&space)
                || game.legal_spaces().contains(&space)
                || game.passive_shared_space_allowed(game.public.active_player, space),
            "last setup space {space:?} unavailable: available={available:?}, legal={:?}, shared={}, used={:?}, active={}, pending={:?}, owner={:?}, house={:?}, rooms={}, free_definition={:?}",
            game.legal_spaces(),
            game.passive_shared_space_allowed(game.public.active_player, space),
            game.public.used,
            game.public.active_player,
            game.pending,
            game.public.players[0].played_cards,
            game.public.players[0].house,
            game.public.players[0].rooms(),
            game.card_set.definition(FREE_OCC),
        );
        game.apply_with_decisions(Action { space, detail })
            .expect("last-person worker action")
    }

    fn assert_e131_offer(game: &Game, space: Space) {
        let pending = game.pending.as_ref().expect("E131 must pause");
        assert_eq!(pending.player, 0);
        assert_eq!(
            pending.kind,
            PendingKind::AfterWorkerPlaceWoodPlayOccupation {
                source_card: "E131".to_owned(),
                trigger_space: space,
            }
        );
    }

    fn resolve(game: &mut Game, detail: Option<Detail>) -> Transition {
        game.resolve_pending_and_resume(PendingResolution::AfterWorkerPlaceWoodPlayOccupation {
            detail,
        })
        .expect("E131 resolution succeeds")
    }

    #[test]
    fn e131_definition_matches_the_ledger_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "E131");
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::Prerequisite { rule }, CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation { spaces }] =>
            {
                assert_eq!(*rule, CardRequirement::MinimumPlayers(3));
                assert_eq!(
                    spaces,
                    &vec![Space::TravelingPlayers, Space::ResourceMarket]
                );
            }
            other => panic!("unexpected E131 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E131 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("E131 contract");
        let normal = tests["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .find(|case| case["id"] == "E131-normal")
            .expect("E131-normal must remain in the contract");
        assert_eq!(normal["expected"]["occupation_played"], true);
        assert_eq!(normal["expected"]["food_delta"], serde_json::json!(-1));
    }

    #[test]
    fn e131_is_collected_once_and_reachable_through_the_default_registry() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == "E131")
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());
        let registry = crate::registry::build_default_registry().expect("default registry");
        let card = registry
            .get_by_external("E131")
            .expect("E131 must be registered");
        assert_eq!(card.to_card_definition(), card_definition());
    }

    #[test]
    fn e131_trigger_space_obeys_the_board_and_three_player_erratum() {
        assert_eq!(E131_OCCUPATION_FOOD_COST, 1);
        assert!(is_e131_trigger_space(Space::TravelingPlayers, 4));
        assert!(!is_e131_trigger_space(Space::TravelingPlayers, 3));
        assert!(!is_e131_trigger_space(Space::TravelingPlayers, 2));
        assert!(is_e131_trigger_space(Space::ResourceMarket, 3));
        assert!(!is_e131_trigger_space(Space::ResourceMarket, 4));
        assert!(!is_e131_trigger_space(Space::ResourceMarket, 2));
        assert!(!is_e131_trigger_space(Space::Forest, 4));
    }

    #[test]
    fn e131_accept_on_last_traveling_players_adds_food_to_printed_cost() {
        let mut game = ready_game(4, 101);
        assert!(matches!(
            last_person_action(&mut game, 4, Space::TravelingPlayers, Detail::None),
            Transition::Paused(_)
        ));
        assert_e131_offer(&game, Space::TravelingPlayers);
        let food_before = game.public.players[0].supply.food;

        assert_eq!(
            resolve(
                &mut game,
                Some(Detail::PlayOccupation {
                    card_id: PAID_OCC.to_owned(),
                }),
            ),
            Transition::Completed
        );
        assert_eq!(
            game.public.players[0].supply.food,
            food_before - 2,
            "printed food 1 plus E131 food 1"
        );
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == PAID_OCC));
        assert!(!game.cards.hands[0].iter().any(|id| id == PAID_OCC));
        assert_eq!(game.public.workers_placed[0], 2);
        assert!(!game.has_pending());
    }

    #[test]
    fn e131_decline_changes_no_food_cards_or_hand() {
        let mut game = ready_game(4, 102);
        assert!(matches!(
            last_person_action(&mut game, 4, Space::TravelingPlayers, Detail::None),
            Transition::Paused(_)
        ));
        assert_e131_offer(&game, Space::TravelingPlayers);
        let food_before = game.public.players[0].supply.food;
        let played_before = game.public.players[0].played_cards.clone();
        let hand_before = game.cards.hands[0].clone();

        assert_eq!(resolve(&mut game, None), Transition::Completed);
        assert_eq!(game.public.players[0].supply.food, food_before);
        assert_eq!(game.public.players[0].played_cards, played_before);
        assert_eq!(game.cards.hands[0], hand_before);
        assert_eq!(game.public.workers_placed[0], 2);
        assert!(!game.has_pending());
    }

    #[test]
    fn e131_first_placement_does_not_open_an_offer() {
        let mut game = e131_game(4, 103);
        give_played_card(&mut game, 0, "E131");
        game.public.players[0].supply.food = 20;

        assert_eq!(
            game.apply_with_decisions(Action {
                space: Space::TravelingPlayers,
                detail: Detail::None,
            })
            .expect("first worker action"),
            Transition::Completed
        );
        assert!(!game.has_pending());
        assert!(game.cards.hands[0].iter().any(|id| id == PAID_OCC));
    }

    #[test]
    fn e131_without_food_does_not_open_an_offer() {
        let mut game = ready_game(4, 104);
        advance_to_owner_second(&mut game, 4);
        game.public.players[0].supply.food = 0;
        // Traveling Players normally pays its accumulated food; remove that
        // payout so this test isolates E131's ability-to-pay gate.
        game.public.accumulations.insert(Space::TravelingPlayers, 0);

        assert_eq!(
            game.apply_with_decisions(Action {
                space: Space::TravelingPlayers,
                detail: Detail::None,
            })
            .expect("worker action without E131 food"),
            Transition::Completed
        );
        assert!(!game.has_pending());
        assert_eq!(game.public.players[0].supply.food, 0);
        assert!(game.cards.hands[0].iter().any(|id| id == PAID_OCC));
    }

    #[test]
    fn e131_three_player_resource_market_erratum_accepts_zero_cost_occupation() {
        let mut game = ready_game(3, 105);
        assert!(matches!(
            last_person_action(
                &mut game,
                3,
                Space::ResourceMarket,
                Detail::MarketChoice(Good::Reed),
            ),
            Transition::Paused(_)
        ));
        assert_e131_offer(&game, Space::ResourceMarket);
        let food_before = game.public.players[0].supply.food;

        assert_eq!(
            resolve(
                &mut game,
                Some(Detail::PlayOccupation {
                    card_id: FREE_OCC.to_owned(),
                }),
            ),
            Transition::Completed
        );
        assert_eq!(game.public.players[0].supply.food, food_before - 1);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == FREE_OCC));
        assert!(!game.has_pending());
    }

    #[test]
    fn e131_four_player_resource_market_control_does_not_trigger() {
        let mut game = ready_game(4, 106);
        assert_eq!(
            last_person_action(&mut game, 4, Space::ResourceMarket, Detail::None),
            Transition::Completed
        );
        assert!(!game.has_pending());
        assert!(game.cards.hands[0].iter().any(|id| id == PAID_OCC));
    }

    #[test]
    fn e131_another_players_last_placement_does_not_trigger_the_owner() {
        let mut game = e131_game(4, 107);
        give_played_card(&mut game, 0, "E131");
        game.public.players[0].supply.food = 20;
        game.public.work_quota = vec![2; 4];
        let setup_spaces = [
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::Fishing,
            Space::GrainSeeds,
            Space::DayLaborer,
            Space::Grove,
        ];
        for space in setup_spaces {
            apply_plain(&mut game, space, Detail::None);
        }
        assert_eq!(game.public.active_player, 3);
        assert_eq!(game.public.workers_placed, vec![2, 2, 2, 1]);

        assert_eq!(
            game.apply_with_decisions(Action {
                space: Space::TravelingPlayers,
                detail: Detail::None,
            })
            .expect("non-owner last worker action"),
            Transition::Completed
        );
        assert!(!game.has_pending());
        assert!(game.cards.hands[0].iter().any(|id| id == PAID_OCC));
    }

    #[test]
    fn e131_first_pause_validates_trigger_space_prerequisite() {
        let mut game = history_game_with_paid_space(4, 112, Space::TravelingPlayers, None);
        give_played_card(&mut game, 0, "E131");
        game.public.players[0].supply.food = 20;
        apply_plain(&mut game, Space::Forest, Detail::None);
        assert!(!game.public.used_by_player[0].contains(&Space::TravelingPlayers));

        assert!(matches!(
            last_person_action(&mut game, 4, Space::TravelingPlayers, Detail::None),
            Transition::Paused(_)
        ));
        assert_e131_offer(&game, Space::TravelingPlayers);
        assert!(!game.public.used_by_player[0].contains(&Space::TravelingPlayers));
        assert_eq!(game.public.workers_placed[0], 1);
        let food_before = game.public.players[0].supply.food;

        assert_eq!(
            resolve(
                &mut game,
                Some(Detail::PlayOccupation {
                    card_id: PAID_OCC.to_owned(),
                }),
            ),
            Transition::Completed
        );
        // The history fixture clears synthetic printed costs; E131 still adds one.
        assert_eq!(game.public.players[0].supply.food, food_before - 1);
        assert!(game.public.used_by_player[0].contains(&Space::TravelingPlayers));
        assert_eq!(game.public.workers_placed[0], 2);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == PAID_OCC));
        assert!(!game.has_pending());
    }

    #[test]
    fn e131_missing_later_history_fails_closed() {
        let mut game = history_game_with_paid_space(4, 116, Space::TravelingPlayers, None);
        give_played_card(&mut game, 0, "E131");
        game.public.players[0].supply.food = 20;
        apply_plain(&mut game, Space::Forest, Detail::None);
        assert_eq!(game.public.workers_placed[0], 1);

        // Simulate a legacy sparse save after the first placement. The current
        // in-flight space must not be mistaken for the whole owner history.
        game.public.used_by_player.clear();
        assert!(matches!(
            last_person_action(&mut game, 4, Space::TravelingPlayers, Detail::None),
            Transition::Completed
        ));
        assert!(!game.has_pending());
        assert_eq!(game.public.workers_placed[0], 2);
    }

    #[test]
    fn e131_first_resume_allows_an_earlier_visit_to_the_same_space() {
        // Use the existing synthetic occupation to supply B151's occupancy
        // exception, so two ordinary placements on Traveling Players are legal.
        let mut game = history_game_with_paid_space(
            4,
            115,
            Space::TravelingPlayers,
            Some(CardEffect::Passive {
                rule: crate::cards::PassiveRule::IgnoreOccupationExceptMeetingPlace,
            }),
        );
        give_played_card(&mut game, 0, "E131");
        give_played_card(&mut game, 0, FREE_OCC);
        game.public.players[0].supply.food = 20;
        game.public.players[0].house = House::Wood;
        game.public.players[0].farm[0].tile = Tile::Room;
        game.public.players[0].farm[1].tile = Tile::Room;
        // This earlier legal visit is unrelated to the current worker's commit.
        apply_plain(&mut game, Space::TravelingPlayers, Detail::None);
        assert!(game.public.used_by_player[0].contains(&Space::TravelingPlayers));

        assert!(matches!(
            last_person_action(&mut game, 4, Space::TravelingPlayers, Detail::None),
            Transition::Paused(_)
        ));
        assert_e131_offer(&game, Space::TravelingPlayers);
        assert_eq!(game.public.workers_placed[0], 1);

        assert_eq!(
            resolve(
                &mut game,
                Some(Detail::PlayOccupation {
                    card_id: PAID_OCC.to_owned(),
                }),
            ),
            Transition::Completed
        );
        assert_eq!(game.public.workers_placed[0], 2);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == PAID_OCC));
        assert!(!game.has_pending());
    }

    #[test]
    fn e131_offer_history_excludes_opponent_only_spaces() {
        let mut game = ready_history_game(4, 109);
        advance_to_owner_second(&mut game, 4);
        assert!(game.public.used.contains(&Space::Forest));
        assert!(!game.public.used_by_player[0].contains(&Space::Forest));

        assert!(matches!(
            game.apply_with_decisions(Action {
                space: Space::TravelingPlayers,
                detail: Detail::None,
            })
            .expect("owner history controls the offer"),
            Transition::Completed
        ));
        assert!(!game.has_pending());
        assert!(game.cards.hands[0].iter().any(|id| id == PAID_OCC));
    }

    #[test]
    fn e131_offer_history_includes_owner_spaces() {
        let mut game = history_game(4, 110, false);
        give_played_card(&mut game, 0, "E131");
        game.public.players[0].supply.food = 20;
        apply_plain(&mut game, Space::Forest, Detail::None);
        assert!(game.public.used_by_player[0].contains(&Space::Forest));

        assert!(matches!(
            last_person_action(&mut game, 4, Space::TravelingPlayers, Detail::None),
            Transition::Paused(_)
        ));
        assert_e131_offer(&game, Space::TravelingPlayers);
        let food_before = game.public.players[0].supply.food;
        assert_eq!(
            resolve(
                &mut game,
                Some(Detail::PlayOccupation {
                    card_id: PAID_OCC.to_owned(),
                }),
            ),
            Transition::Completed
        );
        assert_eq!(game.public.players[0].supply.food, food_before - 1);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == PAID_OCC));
        assert!(!game.has_pending());
    }

    #[test]
    fn e131_chosen_order_resume_preserves_owner_history_and_remaining_effects() {
        let mut game = chosen_order_game(113);
        give_played_card(&mut game, 0, "E131");
        give_played_card(&mut game, 0, FREE_OCC);
        game.public.players[0].supply.food = 20;
        game.public.players[0].supply.wood = 20;
        apply_plain(&mut game, Space::Forest, Detail::None);

        assert!(matches!(
            last_person_action(&mut game, 4, Space::TravelingPlayers, Detail::None),
            Transition::Paused(_)
        ));
        let chosen_order = {
            let pending = game.pending.as_ref().expect("chosen-order pause");
            let PendingKind::ChooseTriggerOrder { triggers, .. } = &pending.kind else {
                panic!("expected ChooseTriggerOrder, got {:?}", pending.kind);
            };
            assert_eq!(triggers.len(), 2);
            let e131 = triggers
                .iter()
                .position(|(card_id, _, _)| card_id == "E131")
                .expect("E131 is one of the triggers");
            let gain = triggers
                .iter()
                .position(|(card_id, _, _)| card_id == FREE_OCC)
                .expect("the synthetic gain is the other trigger");
            vec![e131, gain]
        };

        let saved = serde_json::to_string(&game).expect("serialize chosen-order pause");
        let mut restored: Game =
            serde_json::from_str(&saved).expect("restore chosen-order pause");
        assert_eq!(restored.state_hash(), game.state_hash());
        assert!(matches!(
            restored
                .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
                    chosen_order,
                })
                .expect("chosen order resumes to the E131 offer"),
            Transition::Paused(_)
        ));
        assert_e131_offer(&restored, Space::TravelingPlayers);
        assert_eq!(restored.public.workers_placed[0], 1);
        let food_before = restored.public.players[0].supply.food;
        let wood_before = restored.public.players[0].supply.wood;

        assert_eq!(
            resolve(
                &mut restored,
                Some(Detail::PlayOccupation {
                    card_id: PAID_OCC.to_owned(),
                }),
            ),
            Transition::Completed
        );
        assert_eq!(restored.public.players[0].supply.food, food_before - 1);
        assert_eq!(restored.public.players[0].supply.wood, wood_before + 1);
        assert_eq!(restored.public.workers_placed[0], 2);
        assert!(restored.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == PAID_OCC));
        assert!(!restored.has_pending());
    }

    #[test]
    fn e131_new_occupation_sees_committed_and_in_flight_accumulation_spaces() {
        let mut game = history_game_with_paid_space_and_paid_effect(
            4,
            114,
            Space::Forest,
            None,
            Some(CardEffect::OnPlayGainWoodPerAccumulationSpace),
        );
        give_played_card(&mut game, 0, "E131");
        game.public.players[0].supply.food = 20;
        game.public.players[0].supply.wood = 20;
        apply_plain(&mut game, Space::Forest, Detail::None);
        assert!(matches!(
            last_person_action(&mut game, 4, Space::TravelingPlayers, Detail::None),
            Transition::Paused(_)
        ));
        assert_e131_offer(&game, Space::TravelingPlayers);
        let food_before = game.public.players[0].supply.food;
        let wood_before = game.public.players[0].supply.wood;

        // The new occupation's own on-play effect is the visibility check:
        // Forest is already committed, Traveling Players is still only in the
        // pending action. Distinct accumulation spaces must both contribute.
        assert_eq!(
            resolve(
                &mut game,
                Some(Detail::PlayOccupation {
                    card_id: PAID_OCC.to_owned(),
                }),
            ),
            Transition::Completed
        );
        assert_eq!(game.public.players[0].supply.wood, wood_before + 2);
        assert_eq!(game.public.players[0].supply.food, food_before - 1);
        assert_eq!(game.public.workers_placed[0], 2);
        assert!(!game.has_pending());
    }

    #[test]
    fn e131_second_pause_preserves_last_worker_and_owner_history() {
        let mut game = history_game(4, 111, true);
        give_played_card(&mut game, 0, FREE_OCC);
        game.public.players[0].supply.food = 20;
        game.public.players[0].supply.wood = 20;
        apply_plain(&mut game, Space::Forest, Detail::None);

        // The transport offer is the first interactive pause. Accepting it
        // plays E131 from hand; the first resume segment commits the worker.
        assert!(matches!(
            last_person_action(&mut game, 4, Space::TravelingPlayers, Detail::None),
            Transition::Paused(_)
        ));
        assert!(matches!(
            &game.pending.as_ref().expect("transport pause").kind,
            PendingKind::Custom { source_card, .. } if source_card == FREE_OCC
        ));
        assert!(matches!(
            game.resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed": true, "card_id": "E131"}),
            })
            .expect("transport resolution resumes the worker"),
            Transition::Paused(_)
        ));
        assert_e131_offer(&game, Space::TravelingPlayers);
        assert_eq!(game.public.workers_placed[0], 2);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "E131"));

        // Save at the second pause, then resolve through the already-applied
        // segment. The worker must not be committed a second time.
        let saved = serde_json::to_string(&game).expect("serialize second E131 pause");
        let mut restored: Game = serde_json::from_str(&saved).expect("restore second E131 pause");
        assert_eq!(restored.state_hash(), game.state_hash());
        assert_e131_offer(&restored, Space::TravelingPlayers);
        let food_before = restored.public.players[0].supply.food;
        let workers_before = restored.public.workers_placed.clone();
        assert_eq!(
            resolve(
                &mut restored,
                Some(Detail::PlayOccupation {
                    card_id: PAID_OCC.to_owned(),
                }),
            ),
            Transition::Completed
        );
        assert_eq!(restored.public.players[0].supply.food, food_before - 1);
        assert_eq!(restored.public.workers_placed, workers_before);
        assert!(restored.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == PAID_OCC));
        assert!(!restored.has_pending());
    }

    #[test]
    fn e131_pause_survives_save_and_resume() {
        let mut game = ready_game(4, 108);
        assert!(matches!(
            last_person_action(&mut game, 4, Space::TravelingPlayers, Detail::None),
            Transition::Paused(_)
        ));
        let saved = serde_json::to_string(&game).expect("serialize paused E131 game");
        let mut restored: Game = serde_json::from_str(&saved).expect("deserialize paused game");
        assert_eq!(restored.state_hash(), game.state_hash());
        assert_e131_offer(&restored, Space::TravelingPlayers);
        let food_before = restored.public.players[0].supply.food;

        assert_eq!(
            resolve(
                &mut restored,
                Some(Detail::PlayOccupation {
                    card_id: FREE_OCC.to_owned(),
                }),
            ),
            Transition::Completed
        );
        assert_eq!(restored.public.players[0].supply.food, food_before - 1);
        assert!(restored.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == FREE_OCC));
        assert!(!restored.has_pending());
    }
}
