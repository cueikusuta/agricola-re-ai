// D023 開拓者の魂 (Pioneering Spirit) - per-card definition (Issue #3045, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardKind, PostPlayDestination};

/// Returns the CardDefinition for D023 開拓者の魂 (Pioneering Spirit).
///
/// Minor improvement, no cost, 0 printed points, no prerequisites. The
/// operating authority is ledger row D023 (`data/bga-card-base-ledger.csv`
/// `card_text`), summarized in our own words per AGENTS.md rule 6 (the
/// verbatim printed text stays in the ledger's transcription field only): the
/// card adds an action space that only its owner may use; in rounds 3-5 it
/// performs the plain Renovation action, in rounds 6-8 it gains one of
/// vegetable / boar / cattle.
///
/// The card itself is the persistent owner-only action space (V13), exposed
/// as [`crate::model::Space::PioneeringSpirit`] with round-dependent behavior
/// implemented in `crate::d023_pioneering_spirit_ops`:
/// - Rounds 3–5: plain Renovation action (no additional improvement).
/// - Rounds 6–8: choose 1 vegetable, 1 boar, or 1 cattle; livestock uses the
///   ordinary housing/cooking/discard placement rules.
/// - Rounds 1–2 and 9–14: inactive (no worker placement on the space).
///
/// The card has no `CardEffect` vocabulary entries: the printed text grants
/// no on-play or passive good, and the action space is driven directly from
/// the played card ID. Registered through the `build.rs` per-card collector
/// into `all_per_card_definitions()` and the default deal pool.
///
/// Sources: ledger `card_text` (operating authority);
/// `docs/rule-decisions.md` (2026-12-14 investigation),
/// `data/bga-card-specs/D023.json`, `data/bga-card-tests/D023.json`;
/// Revised Compendium v4.1, BGA Wiki https://agricola.cloudfree.jp/?p=2898,
/// BGA forum p=228268.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D023".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_a_cards,
        verified_basic_card_set, CardDefinition, CardKind, CardSet, PostPlayDestination,
    };
    use crate::d023_pioneering_spirit_ops::{
        mode_for_round, owns_card, usable_by_owner, PioneeringSpiritMode,
    };
    use crate::engine::{Action, AnimalPlan, ConstructionPayment, Detail, RenovationTarget};
    use crate::model::{
        Animal, Config, Game, Good, House, Improvement, Pasture, Player, Space, Supply, Tile,
    };
    use crate::policy::{DetailPolicy, SimpleDetails};

    const CARD: &str = "D023";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D023.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D023.json"
    ));

    /// Deterministic dealt setup for `players` seats: every seat holds
    /// 7 occupations + 7 minor improvements (no duplicate IDs) and seat 0
    /// additionally holds D023 in hand.
    struct D023Setup {
        config: Config,
        cards: CardSet,
        hands: Vec<Vec<String>>,
    }

    fn d023_setup_for(players: usize) -> D023Setup {
        // card_set_for_game already includes D023 via build.rs's per-card
        // collector and the default registry; pushing it again would duplicate.
        let cards = card_set_for_game(players, true);
        let per_seat = 7;
        let total = per_seat * players;
        let occs: Vec<String> = cards
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .take(total)
            .map(|c| c.id.clone())
            .collect();
        let minors: Vec<String> = cards
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id != CARD)
            .take(total)
            .map(|c| c.id.clone())
            .collect();
        assert_eq!(occs.len(), total);
        assert_eq!(minors.len(), total);
        let mut hands = Vec::with_capacity(players);
        for seat in 0..players {
            let mut hand = occs[seat * per_seat..(seat + 1) * per_seat].to_vec();
            let minor_offset = seat * per_seat - usize::from(seat > 0);
            hand.extend(minors.iter().skip(minor_offset).take(per_seat).cloned());
            if seat == 0 {
                // Seat 0 trades one minor improvement for D023 itself.
                hand.pop();
                hand.push(CARD.to_owned());
            }
            hands.push(hand);
        }
        let config = Config {
            players,
            seed: 2301,
            additional_action_space_enabled: false,
        };
        D023Setup {
            config,
            cards,
            hands,
        }
    }

    fn d023_setup() -> D023Setup {
        d023_setup_for(2)
    }

    /// Play D023 through the real MeetingPlace route, then advance to `round`
    /// through real logged worker placements only, so the state stays exactly
    /// replayable from the setup (save/load and log replays reproduce it).
    /// Returns a fresh work phase at the start of `round` with seat 0 to act.
    fn game_with_played_d023_unzeroed(round: u8) -> Game {
        game_with_played_d023_and_extra_unzeroed(round, &[])
    }

    /// Same as [`game_with_played_d023_unzeroed`] but the listed `(seat, card)`
    /// pairs are also held played (A025/B145 fixture surgery in the D077
    /// idiom: the ids are pulled out of the deal first so the played-card
    /// partition stays duplicate-free).
    fn game_with_played_d023_and_extra_unzeroed(round: u8, extra: &[(usize, &str)]) -> Game {
        game_with_played_d023_and_extra_unzeroed_for(2, round, extra)
    }

    /// Player-count variant of [`game_with_played_d023_and_extra_unzeroed`].
    /// Cards whose printed prerequisite needs more players (e.g. B145) only
    /// exist in the larger pools, and a mid-round Bassinet share is only
    /// observable while the round still has pending seats, so both review
    /// fixtures run on the 3-player game.
    fn game_with_played_d023_and_extra_unzeroed_for(
        players: usize,
        round: u8,
        extra: &[(usize, &str)],
    ) -> Game {
        let setup = d023_setup_for(players);
        let mut game =
            Game::with_cards_and_hands_with_start_player(setup.config, setup.cards, setup.hands, 0)
                .unwrap_or_else(|e| panic!("{players}-player game with D023 in hand: {e}"));
        for (_, id) in extra {
            game.cards.undealt.retain(|card| card != id);
            for hand in game.cards.hands.iter_mut() {
                hand.retain(|card| card != id);
            }
        }
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        })
        .expect("D023 is free to play on MeetingPlace");
        assert_eq!(game.public.players[0].played_cards, vec![CARD]);
        for (seat, id) in extra {
            game.public.players[*seat]
                .played_cards
                .push((*id).to_owned());
        }
        // Advance only while the target round has not opened: the round
        // transition inside the last placement of the previous round already
        // leaves a fresh work phase, so a placement loop keyed on the active
        // player would run past the target round. Every placement is a real
        // logged move on a simple Detail::None space, so the state stays
        // replayable; seat 0 draws only food (eaten or turned into begging
        // markers by the harvests) and seat 1 only building materials that no
        // assertion reads.
        advance_to_round(&mut game, round);
        if round >= 2 {
            assert_eq!(game.public.active_player, 0);
            assert!(game.public.workers_placed.iter().all(|&w| w == 0));
        }
        game.validate().expect("valid state at target round");
        game
    }

    /// Advance through real logged worker placements until `round` opens.
    /// Every placement is a simple Detail::None space on a seat-specific list
    /// of board spaces, so the log stays replayable and no assertion reads
    /// the gains.
    fn advance_to_round(game: &mut Game, round: u8) {
        let seat_spaces: &[&[Space]] = match game.config.players {
            2 => &[
                &[Space::DayLaborer, Space::Fishing],
                &[Space::Forest, Space::ClayPit, Space::ReedBank],
            ],
            3 => &[
                &[Space::DayLaborer, Space::Fishing],
                &[Space::Forest, Space::ClayPit],
                &[Space::Grove, Space::Hollow],
            ],
            _ => &[
                &[Space::DayLaborer, Space::Fishing],
                &[Space::Forest, Space::ClayPit],
                &[Space::Grove, Space::Hollow],
                &[Space::Copse, Space::TravelingPlayers],
            ],
        };
        while game.public.round < round {
            let seat = game.public.active_player;
            let space = seat_spaces[seat]
                .iter()
                .copied()
                .find(|s| game.available_spaces().contains(s))
                .unwrap_or_else(|| {
                    panic!(
                        "no simple space open for seat {seat} in round {}",
                        game.public.round
                    )
                });
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap_or_else(|e| panic!("advance via {space:?}: {e}"));
        }
        assert_eq!(game.public.round, round);
    }

    /// Same advancement as [`game_with_played_d023_unzeroed`], plus the direct
    /// supply zeroing the placement tests rely on. The zeroing is not
    /// replayable, so save/load and log-replay round-trips must use
    /// [`game_with_played_d023_unzeroed`].
    fn game_with_played_d023(round: u8) -> Game {
        let mut game = game_with_played_d023_unzeroed(round);
        for p in &mut game.public.players {
            p.supply = Supply::default();
        }
        game.validate().expect("valid zeroed state at target round");
        game
    }

    /// Set connected room tiles on `player` for `rooms` in 2..=5.
    fn set_room_count(player: &mut Player, rooms: usize) {
        match rooms {
            2 => {}
            3 => player.farm[1].tile = Tile::Room,
            4 => {
                player.farm[1].tile = Tile::Room;
                player.farm[6].tile = Tile::Room;
            }
            5 => {
                player.farm[1].tile = Tile::Room;
                player.farm[6].tile = Tile::Room;
                player.farm[2].tile = Tile::Room;
            }
            other => panic!("unsupported test room count {other}"),
        }
        assert_eq!(player.rooms(), rooms);
    }

    fn plain_renovation_detail() -> Detail {
        Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        }
    }

    fn vegetable_detail() -> Detail {
        Detail::MarketChoice(Good::Vegetable)
    }

    fn animal_detail(animal: Animal, configure: impl FnOnce(&mut AnimalPlan)) -> Detail {
        let mut plan = AnimalPlan {
            animal,
            to_pastures: vec![],
            to_stables: vec![],
            pet: false,
            cook: 0,
            discard: 0,
            to_cards: vec![],
        };
        configure(&mut plan);
        Detail::Animals(plan)
    }

    // ---------------- definition / registry / sources ----------------

    #[test]
    fn d023_definition_matches_the_ledger_summary_and_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert!(definition.effects.is_empty());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);

        // The ledger row is the operating authority; its verbatim printed
        // text stays in the ledger's transcription field only (AGENTS.md
        // rule 6). The spec's post-play note records the same confirmed
        // interpretation in our own words and is what this test pins.
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D023 spec JSON");
        let spec_notes = spec["post_play"]["notes"]
            .as_str()
            .expect("post_play notes");
        assert!(spec_notes.contains("Owner-only action space"));
        assert!(spec_notes.contains("rounds 3-5 (Renovation)"));
        assert!(spec_notes.contains("rounds 6-8"));
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(
            spec["post_play"]["notes"]
                .as_str()
                .expect("post_play notes"),
            "Owner-only action space active in rounds 3-5 (Renovation) and rounds 6-8 (1 vegetable, 1 boar, or 1 cattle); inactive in rounds 1-2 and 9-14"
        );
        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("D023 contract JSON");
        let ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(
            ids,
            vec!["D023-rounds3to5", "D023-rounds6to8", "D023-inactive-rounds"]
        );
        assert_eq!(mode_for_round(1), PioneeringSpiritMode::Inactive);
        assert_eq!(mode_for_round(3), PioneeringSpiritMode::Renovate);
        assert_eq!(mode_for_round(6), PioneeringSpiritMode::ChooseGain);
        assert_eq!(mode_for_round(9), PioneeringSpiritMode::Inactive);
    }

    #[test]
    fn d023_is_collected_exactly_once_by_the_per_card_registry() {
        let collected: Vec<CardDefinition> = all_per_card_definitions()
            .into_iter()
            .filter(|card| card.id == CARD)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());
        assert!(verified_band_a_cards().iter().any(|card| card.id == CARD));
        assert!(verified_basic_card_set(2)
            .expect("two-player preset")
            .definition(CARD)
            .is_none());
        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .unwrap_or_else(|| panic!("D023 must join the {players}-player pool"));
            assert_eq!(card, &card_definition());
        }
        assert!(crate::registry::build_default_registry()
            .expect("default registry builds")
            .get_by_external(CARD)
            .is_some());
    }

    // ---------------- play path and round window ----------------

    #[test]
    fn d023_plays_for_free_and_stays_in_played_area() {
        let game = game_with_played_d023(3);
        assert_eq!(game.public.players[0].played_cards, vec![CARD]);
        assert_eq!(game.public.players[0].supply, Supply::default());
        assert!(owns_card(&game.public.players[0]));
        assert!(!owns_card(&game.public.players[1]));
        assert!(usable_by_owner(&game.public.players[0], 3));
        assert!(!usable_by_owner(&game.public.players[1], 3));
        assert!(game.save_json().expect("save").contains("\"D023\""));
    }

    #[test]
    fn d023_space_is_available_only_in_rounds_3_to_8_for_its_owner() {
        for round in 1..=14u8 {
            let mut game = game_with_played_d023(round);
            let expected = (3..=8).contains(&round);
            assert_eq!(
                game.available_spaces().contains(&Space::PioneeringSpirit),
                expected,
                "round {round} availability"
            );
            if expected {
                let detail = if round <= 5 {
                    plain_renovation_detail()
                } else {
                    vegetable_detail()
                };
                assert!(game.legal_spaces().contains(&Space::PioneeringSpirit));
                // Non-owner cannot use the space in an active round.
                let mut other = game.clone();
                other.public.active_player = 1;
                other.public.workers_placed = vec![0, 0];
                assert!(!other.available_spaces().contains(&Space::PioneeringSpirit));
                let before = other.save_json().expect("save");
                assert!(other
                    .apply(Action {
                        space: Space::PioneeringSpirit,
                        detail: detail.clone(),
                    })
                    .is_err());
                assert_eq!(other.save_json().expect("save after rejection"), before);

                // Owner can use it once per round.
                game.public.players[0].supply.clay = 20;
                game.public.players[0].supply.reed = 20;
                game.public.players[0].supply.stone = 20;
                let detail = if round <= 5 {
                    plain_renovation_detail()
                } else {
                    vegetable_detail()
                };
                game.apply(Action {
                    space: Space::PioneeringSpirit,
                    detail,
                })
                .unwrap_or_else(|e| panic!("owner use in round {round} failed: {e}"));
                assert!(game.public.used.contains(&Space::PioneeringSpirit));
                assert_eq!(game.public.space_occupants[&Space::PioneeringSpirit], 1);
                assert_eq!(
                    game.public.space_occupant_owner[&Space::PioneeringSpirit],
                    0
                );
                game.validate()
                    .unwrap_or_else(|e| panic!("invalid state in round {round}: {e}"));
            } else {
                let before = game.save_json().expect("save");
                assert!(game
                    .apply(Action {
                        space: Space::PioneeringSpirit,
                        detail: plain_renovation_detail(),
                    })
                    .is_err());
                assert_eq!(game.save_json().expect("save after rejection"), before);
            }
        }
    }

    // ---------------- rounds 3-5: plain Renovation ----------------

    #[test]
    fn d023_rounds_3_to_5_performs_the_normal_renovation_action() {
        for round in 3..=5u8 {
            let mut game = game_with_played_d023(round);
            let p = &mut game.public.players[0];
            set_room_count(p, 3);
            p.supply.clay = 20;
            p.supply.reed = 20;
            p.supply.stone = 20;
            p.supply.wood = 20;
            p.supply.food = 20;
            let before = p.supply.clone();

            game.apply(Action {
                space: Space::PioneeringSpirit,
                detail: plain_renovation_detail(),
            })
            .unwrap_or_else(|e| panic!("round {round} renovation failed: {e}"));
            let p = &game.public.players[0];
            // Normal renovation from a 3-room wooden house to clay:
            // 1 clay per room plus 1 reed, with no bonus improvement.
            assert_eq!(p.house, House::Clay);
            assert_eq!(p.supply.clay, before.clay - 3);
            assert_eq!(p.supply.reed, before.reed - 1);
            assert_eq!(p.supply.wood, before.wood);
            assert_eq!(p.supply.stone, before.stone);
            assert_eq!(p.supply.food, before.food);
            assert!(p.improvements.is_empty(), "no bonus improvement is granted");
            game.validate()
                .unwrap_or_else(|e| panic!("invalid state after round {round} renovation: {e}"));

            // Reuse in the same round is blocked (one person per space).
            assert!(!game.legal_spaces().contains(&Space::PioneeringSpirit));
            assert!(game
                .apply(Action {
                    space: Space::PioneeringSpirit,
                    detail: plain_renovation_detail(),
                })
                .is_err());
        }
    }

    #[test]
    fn d023_renovation_respects_explicit_target_forbidden_renovation_and_extra_restrictions() {
        // Explicit target: clay -> stone, no bonus improvement.
        let mut game = game_with_played_d023(4);
        let p = &mut game.public.players[0];
        set_room_count(p, 3);
        p.house = House::Clay;
        p.supply.stone = 20;
        p.supply.reed = 20;
        p.supply.food = 20;
        let before = p.supply.clone();
        game.apply(Action {
            space: Space::PioneeringSpirit,
            detail: Detail::WithConstructionPayment {
                detail: Box::new(Detail::RenovateDetailed {
                    bonus_improvement: None,
                    instant_baking: vec![],
                    purchase_mode: crate::engine::PurchaseMode::Auto,
                    pastures: vec![],
                    occupancy: None,
                }),
                payment: ConstructionPayment::RenovationTo {
                    target: RenovationTarget::Stone,
                    with_wood: false,
                },
            },
        })
        .expect("explicit clay->stone renovation through D023");
        // Normal renovation from a 3-room clay house to stone: 3 stone + 1 reed.
        assert_eq!(game.public.players[0].house, House::Stone);
        assert_eq!(game.public.players[0].supply.stone, before.stone - 3);
        assert_eq!(game.public.players[0].supply.reed, before.reed - 1);
        game.validate().expect("valid explicit renovation");

        // No bonus improvement, no fences, no instant bake on the plain action.
        for detail in [
            Detail::Renovate {
                bonus_improvement: Some(Improvement::Joinery),
                instant_bake: 0,
                pastures: vec![],
            },
            Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 1,
                pastures: vec![],
            },
            Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![vec![10]],
            },
        ] {
            let mut forbidden_extra = game_with_played_d023(4);
            forbidden_extra.public.players[0].supply.clay = 20;
            forbidden_extra.public.players[0].supply.reed = 20;
            let before = forbidden_extra.save_json().expect("save");
            assert!(forbidden_extra
                .apply(Action {
                    space: Space::PioneeringSpirit,
                    detail,
                })
                .is_err());
            assert_eq!(forbidden_extra.save_json().expect("save after"), before);
        }

        // Renovation forbidden by a played card (e.g. A010 Wooden Shed).
        let mut blocked = game_with_played_d023(4);
        blocked.public.players[0].supply.clay = 20;
        blocked.public.players[0].supply.reed = 20;
        blocked.public.players[0].renovation_forbidden = true;
        assert!(blocked
            .apply(Action {
                space: Space::PioneeringSpirit,
                detail: plain_renovation_detail(),
            })
            .is_err());
        assert_eq!(blocked.public.players[0].house, House::Wood);

        // Insufficient resources must not partially spend anything.
        let mut short = game_with_played_d023(4);
        short.public.players[0].supply.clay = 1;
        short.public.players[0].supply.reed = 1;
        let before = short.save_json().expect("save");
        assert!(short
            .apply(Action {
                space: Space::PioneeringSpirit,
                detail: plain_renovation_detail(),
            })
            .is_err());
        assert_eq!(short.save_json().expect("save after"), before);
    }

    #[test]
    fn d023_renovation_fires_downstream_renovation_events() {
        let mut game = game_with_played_d023(4);
        // Seat 1 owns D077 再生レンガ (gain 1 clay per room whenever any player
        // renovates to a stone house). Pull it out of the deal first so the
        // played-card partition stays duplicate-free.
        game.cards.undealt.retain(|id| id != "D077");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != "D077");
        }
        game.public.players[1].played_cards.push("D077".to_owned());
        let p = &mut game.public.players[0];
        set_room_count(p, 3);
        p.house = House::Clay;
        p.supply.stone = 20;
        p.supply.reed = 20;
        game.public.players[1].supply.clay = 0;

        game.apply(Action {
            space: Space::PioneeringSpirit,
            detail: Detail::WithConstructionPayment {
                detail: Box::new(plain_renovation_detail()),
                payment: ConstructionPayment::RenovationTo {
                    target: RenovationTarget::Stone,
                    with_wood: false,
                },
            },
        })
        .expect("D023 renovation fires downstream triggers");
        assert_eq!(game.public.players[0].house, House::Stone);
        assert_eq!(game.public.players[1].supply.clay, 3);
        game.validate()
            .expect("valid state after downstream renovation trigger");
    }

    // ---------------- rounds 6-8: choose 1 vegetable, boar, or cattle ----------------

    #[test]
    fn d023_rounds_6_to_8_gains_one_vegetable() {
        for round in 6..=8u8 {
            let mut game = game_with_played_d023(round);
            game.apply(Action {
                space: Space::PioneeringSpirit,
                detail: vegetable_detail(),
            })
            .unwrap_or_else(|e| panic!("round {round} vegetable gain failed: {e}"));
            let p = &game.public.players[0];
            assert_eq!(p.supply.vegetable, 1);
            assert_eq!(p.supply.grain, 0);
            assert_eq!(p.supply.food, 0);
            assert_eq!(p.animal_count(Animal::Boar), 0);
            assert_eq!(p.animal_count(Animal::Cattle), 0);
            game.validate()
                .unwrap_or_else(|e| panic!("invalid state after round {round} vegetable: {e}"));
        }
    }

    #[test]
    fn d023_rounds_6_to_8_gains_boar_or_cattle_with_normal_livestock_rules() {
        // 1 boar placed in an existing pasture (fixture surgery like B015:
        // tile, pasture record, and the cell's full border must agree).
        let mut pastured = game_with_played_d023(6);
        {
            let owner = &mut pastured.public.players[0];
            owner.farm[2].tile = Tile::Pasture { id: 1 };
            owner.pastures.push(Pasture {
                id: 1,
                cells: vec![2],
                animal: None,
                quantity: 0,
            });
            owner.fences.extend(crate::model::cell_edges(2));
        }
        pastured
            .apply(Action {
                space: Space::PioneeringSpirit,
                detail: animal_detail(Animal::Boar, |plan| {
                    plan.to_pastures.push((1, 1));
                }),
            })
            .expect("boar gain into a pasture");
        assert_eq!(pastured.public.players[0].animal_count(Animal::Boar), 1);
        assert_eq!(pastured.public.players[0].supply.vegetable, 0);
        pastured.validate().expect("valid boar pasture state");

        // 1 cattle cooked on a 4-food hearth (ordinary cooking conversion).
        // Move the hearth out of the market so the major-improvement
        // partition stays single-location (b027 give_improvement idiom).
        let mut cooked = game_with_played_d023(7);
        let hearth_index = cooked
            .public
            .improvement_market
            .iter()
            .position(|&entry| entry == Improvement::Hearth4)
            .expect("Hearth4 starts in the market");
        cooked.public.improvement_market.remove(hearth_index);
        cooked.public.players[0]
            .improvements
            .push(Improvement::Hearth4);
        cooked
            .apply(Action {
                space: Space::PioneeringSpirit,
                detail: animal_detail(Animal::Cattle, |plan| {
                    plan.cook = 1;
                }),
            })
            .expect("cattle gain cooked on Hearth4");
        assert_eq!(cooked.public.players[0].supply.food, 4);
        assert_eq!(cooked.public.players[0].animal_count(Animal::Cattle), 0);
        cooked.validate().expect("valid cooked cattle state");

        // 1 animal discarded when there is no housing (ordinary discard rule).
        let mut discarded = game_with_played_d023(8);
        discarded
            .apply(Action {
                space: Space::PioneeringSpirit,
                detail: animal_detail(Animal::Cattle, |plan| {
                    plan.discard = 1;
                }),
            })
            .expect("cattle gain discarded");
        assert_eq!(discarded.public.players[0].animal_count(Animal::Cattle), 0);
        assert_eq!(discarded.public.players[0].supply.food, 0);
        discarded.validate().expect("valid discarded cattle state");
    }

    #[test]
    fn d023_rejects_out_of_scope_gains_and_persists_across_rounds() {
        // Renovation detail is rejected in rounds 6–8; gain details in 3–5.
        let mut r5 = game_with_played_d023(5);
        let before = r5.save_json().expect("save");
        assert!(r5
            .apply(Action {
                space: Space::PioneeringSpirit,
                detail: vegetable_detail(),
            })
            .is_err());
        assert_eq!(r5.save_json().expect("save after"), before);

        let mut r6 = game_with_played_d023(6);
        r6.public.players[0].supply.clay = 20;
        r6.public.players[0].supply.reed = 20;
        let before = r6.save_json().expect("save");
        assert!(r6
            .apply(Action {
                space: Space::PioneeringSpirit,
                detail: plain_renovation_detail(),
            })
            .is_err());
        assert_eq!(r6.save_json().expect("save after"), before);
        // Sheep is not one of the offered species.
        assert!(r6
            .apply(Action {
                space: Space::PioneeringSpirit,
                detail: animal_detail(Animal::Sheep, |plan| {
                    plan.discard = 1;
                }),
            })
            .is_err());
        assert_eq!(r6.save_json().expect("save after sheep"), before);

        // Save/load/replay round-trip of a real D023 placement. The state comes
        // from the unzeroed helper, so the whole log replays from the setup.
        let mut r6_gain = game_with_played_d023_unzeroed(6);
        r6_gain
            .apply(Action {
                space: Space::PioneeringSpirit,
                detail: vegetable_detail(),
            })
            .expect("vegetable gain");
        let saved = r6_gain.save_json().expect("save");
        let loaded = Game::load_json(&saved).expect("load");
        assert_eq!(loaded.public, r6_gain.public);
        assert_eq!(loaded.state_hash(), r6_gain.state_hash());
        let setup = d023_setup();
        let replay = Game::replay_with_setup_and_start_player(
            setup.config,
            setup.cards,
            Some(setup.hands),
            Some(0),
            &r6_gain.log.events,
        )
        .expect("replay");
        assert_eq!(replay.public, r6_gain.public);
        assert_eq!(replay.state_hash(), r6_gain.state_hash());
    }

    // ---------------- review P1-1: no shared-space leak ----------------

    #[test]
    fn d023_first_use_never_becomes_the_bassinet_share_target() {
        // Seat 0 owns D023, seat 1 owns A025 乳母車 (Bassinet). The owner uses
        // the personal space as the round's first placement: before the
        // virtual-space exclusion this recorded it as
        // `first_non_accum_space_used`, and the Bassinet owner — who does not
        // own D023 — then saw `PioneeringSpirit` in `legal_spaces()` (and in
        // the preview's shared-space gate) while the apply path rejected every
        // detail with "Pioneering Spirit (D023) is not available", aborting
        // the game.
        // 3-player game: seat 2 keeps a pending placement so the positive
        // control's Bassinet share below is observable mid-round — in a
        // 2-player game the share always completes the round and the
        // per-round reset wipes `bassinet_first_occupied_used` before any
        // assertion can read it.
        let mut game = game_with_played_d023_and_extra_unzeroed_for(3, 4, &[(1, "A025")]);
        assert_eq!(game.public.players[1].played_cards, vec!["A025"]);
        {
            // The unzeroed game keeps the starting supplies: fund the plain
            // 2-room wood→clay renovation explicitly.
            let p = &mut game.public.players[0];
            p.supply.reed = 20;
            p.supply.clay = 20;
        }
        game.apply(Action {
            space: Space::PioneeringSpirit,
            detail: plain_renovation_detail(),
        })
        .expect("the D023 owner uses the personal space first");
        assert_eq!(
            game.public
                .space_occupant_owner
                .get(&Space::PioneeringSpirit),
            Some(&0)
        );
        assert_ne!(
            game.public.first_non_accum_space_used,
            Some(Space::PioneeringSpirit)
        );

        // Seat 1 (Bassinet owner, no D023) must not see the personal space in
        // any legality entry point, and the rejected re-entry must not change
        // state.
        game.public.active_player = 1;
        let before = game.save_json().expect("save");
        assert!(!game.available_spaces().contains(&Space::PioneeringSpirit));
        assert!(!game.legal_spaces().contains(&Space::PioneeringSpirit));
        assert!(!game.passive_shared_space_allowed(1, Space::PioneeringSpirit));
        assert!(game
            .apply(Action {
                space: Space::PioneeringSpirit,
                detail: plain_renovation_detail(),
            })
            .is_err());
        assert_eq!(game.save_json().expect("save after rejection"), before);

        // Positive control: the Bassinet still shares the next ordinary
        // non-accumulating space another player uses alone. Seat 1 first
        // fills their turn, seat 2 completes round 4, and seat 0's round-5
        // placement lands on the Day Laborer, which becomes the recorded
        // first non-accumulating space and the Bassinet share target. Seat 2
        // still owes round 5's placement, so the share below stays mid-round.
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("seat 1 places normally");
        game.apply(Action {
            space: Space::Grove,
            detail: Detail::None,
        })
        .expect("seat 2 completes round 4");
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("seat 0 places on the Day Laborer");
        assert_eq!(
            game.public.first_non_accum_space_used,
            Some(Space::DayLaborer)
        );
        assert!(game.legal_spaces().contains(&Space::DayLaborer));
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("the Bassinet shares the Day Laborer");
        assert!(game.public.players[1].bassinet_first_occupied_used);
        game.validate().expect("valid state after the share");
    }

    // ---------------- review P1-2: reed-for-wood tender ----------------

    #[test]
    fn d023_renovate_wraps_the_reed_for_wood_tender_like_the_redevelopment_arms() {
        // Seat 0 owns D023 and B145 柴結び (Brushwood Collector,
        // PassiveRule::ConstructionReedForWood). With no reed, the only
        // payable clay-renovation quote is the explicit wood tender. The
        // automatic detail policy must emit the wrapped WithConstructionPayment
        // form — the shape the engine's PioneeringSpirit ConstructionPayment
        // arms already accept — instead of a bare Renovate the engine would
        // reject with "not enough resources for this renovation target or
        // payment". The game is 3-player because B145's printed
        // MinimumPlayers(3) prerequisite keeps it out of the 2-player pool
        // entirely (a played-area surgery cannot conjure a definition the
        // set lacks); the surgery itself only moves the dealt B145 into the
        // played area, and the tender payment is player-count agnostic.
        let mut game = game_with_played_d023_and_extra_unzeroed_for(3, 4, &[(0, "B145")]);
        {
            let p = &mut game.public.players[0];
            set_room_count(p, 3);
            p.supply.reed = 0;
            p.supply.clay = 3;
            p.supply.wood = 2;
        }
        let observation = game.observation(game.public.active_player).unwrap();
        let action = SimpleDetails
            .produce(&observation, Space::PioneeringSpirit)
            .expect("the wood tender makes the renovation payable");
        assert!(matches!(
            action.detail,
            Detail::WithConstructionPayment {
                payment: ConstructionPayment::Renovation,
                ..
            }
        ));
        game.apply(action)
            .expect("engine accepts the wrapped reed-for-wood tender");
        let p = &game.public.players[0];
        assert_eq!(p.house, House::Clay);
        assert_eq!(p.supply.clay, 0);
        assert_eq!(p.supply.wood, 1);
        assert_eq!(p.supply.reed, 0);
        game.validate().expect("valid state after the tender");
    }

    // ---------------- review P2-3: reuse and multiplayer coverage ----------------

    #[test]
    fn d023_reuses_the_space_across_the_r5_to_r6_band_switch_in_one_game() {
        // One real game across the band switch: the R5 renovation leaves the
        // space in `used`, the round boundary resets it, and the R6 vegetable
        // arm is usable again — per-round reuse plus the round-dependent mode
        // switch, both inside a single replayable game.
        let mut game = game_with_played_d023_unzeroed(5);
        {
            let p = &mut game.public.players[0];
            set_room_count(p, 3);
            p.supply.clay = 20;
            p.supply.reed = 20;
        }
        game.apply(Action {
            space: Space::PioneeringSpirit,
            detail: plain_renovation_detail(),
        })
        .expect("R5 renovation through the personal space");
        assert_eq!(game.public.players[0].house, House::Clay);
        assert!(game.public.used.contains(&Space::PioneeringSpirit));
        assert!(!game.available_spaces().contains(&Space::PioneeringSpirit));

        advance_to_round(&mut game, 6);
        assert!(!game.public.used.contains(&Space::PioneeringSpirit));
        game.apply(Action {
            space: Space::PioneeringSpirit,
            detail: vegetable_detail(),
        })
        .expect("R6 vegetable gain after the band switch");
        assert_eq!(game.public.players[0].supply.vegetable, 1);
        game.validate().expect("valid state after the band switch");
    }

    #[test]
    fn d023_appears_in_multiplayer_games_for_its_owner_only() {
        for players in [3usize, 4] {
            let setup = d023_setup_for(players);
            let mut game = Game::with_cards_and_hands_with_start_player(
                setup.config,
                setup.cards,
                setup.hands,
                0,
            )
            .unwrap_or_else(|e| panic!("{players}-player game with D023: {e}"));
            game.apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: CARD.to_owned(),
                },
            })
            .unwrap_or_else(|e| panic!("play D023 in a {players}-player game: {e}"));
            advance_to_round(&mut game, 3);
            assert_eq!(game.public.active_player, 0);
            // The owner sees the space in every legality entry point and the
            // automatic policy produces the R3-5 renovation detail; the other
            // seats never do.
            {
                let p = &mut game.public.players[0];
                p.supply.clay = 20;
                p.supply.reed = 20;
            }
            assert!(game.available_spaces().contains(&Space::PioneeringSpirit));
            assert!(game.legal_spaces().contains(&Space::PioneeringSpirit));
            let observation = game.observation(0).unwrap();
            assert!(SimpleDetails
                .produce(&observation, Space::PioneeringSpirit)
                .is_some_and(|action| matches!(action.detail, Detail::Renovate { .. })));
            for seat in 1..players {
                let mut other = game.clone();
                other.public.active_player = seat;
                assert!(
                    !other.available_spaces().contains(&Space::PioneeringSpirit),
                    "seat {seat} must not see D023 in a {players}-player game"
                );
                assert!(!other.legal_spaces().contains(&Space::PioneeringSpirit));
            }
            game.validate().expect("valid multiplayer state");
        }
    }
}
