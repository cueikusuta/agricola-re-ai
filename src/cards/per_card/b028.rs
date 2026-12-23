// B028 林学教育 (Forestry Studies) - per-card definition (Issue #2872).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::{Good, Space};

/// Returns the CardDefinition for B028 林学教育 (Forestry Studies).
///
/// Consul Dirigens minor improvement, cost 2 food, 0 printed points, no
/// prerequisite. Each time the owner uses the accumulation space 「森林」
/// (Forest — Copse 雑木林 and Grove 木立 never trigger it), they may return
/// 2 wood from their supply onto that space and play 1 occupation from hand
/// without paying its occupation cost. The offer, the accept/decline
/// decision and the wood-return + free-play body all run through the normal
/// after-worker dispatcher in the E015 釘入れかご shape
/// (`PendingKind::AfterWorkerPlaceWoodPlayOccupation`); the returned wood
/// rejoins the Forest accumulation counter (`place_good_on_space` routes the
/// space's native good there) for the next visitor, and the occupation goes
/// through the canonical play helper at fee 0. The offer only opens when
/// 2 wood is payable and at least one hand occupation is playable at fee 0
/// (printed prerequisites included, via the canonical can-play check in
/// the dispatcher). Sources: ledger card_text
/// (data/bga-card-base-ledger.csv, 「累積スペース「森林」を使うたびに、
/// 木材2をそのスペースに戻せば、職業コストなしで職業を1枚出せる。」) and
/// data/bga-card-specs/B028.json (BGA wiki
/// https://agricola.cloudfree.jp/?p=3229, BGA forum
/// https://ca.boardgamearena.com/forum/viewtopic.php?t=27938 and the
/// Unofficial Compendium v4.1 cross-check: trigger is strictly the Forest
/// accumulation space, optional return of 2 wood to Forest, waiving the
/// occupation cost).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B028".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 2)],
        points: 0,
        effects: vec![CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation {
            spaces: vec![Space::Forest],
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{card_set_for_game, CardEffect, CardKind, PostPlayDestination};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    /// Seat 0 holds B028; the remaining minors/occupations fill the two hands
    /// (the b018 per-card harness shape).
    fn b028_game(seed: u64) -> Game {
        b028_game_with(seed, false)
    }

    fn b028_game_with(seed: u64, additional_spaces: bool) -> Game {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition("B028").is_some(),
            "B028 joins the pool through the per-card collection"
        );
        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "B028")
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
        hands[0].push("B028".to_owned());
        hands[0].extend(minors.iter().take(6).cloned());
        hands[0].extend(occupations.iter().take(7).cloned());
        hands[1].extend(minors.iter().skip(6).take(7).cloned());
        hands[1].extend(occupations.iter().skip(7).take(7).cloned());
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed,
                additional_action_space_enabled: additional_spaces,
            },
            set,
            hands,
            0,
        )
        .expect("game setup")
    }

    /// The first seat-0 hand occupation without an on-play choice
    /// requirement, so the accepted answer is a plain `PlayOccupation`.
    fn pick_plain_occupation(game: &Game) -> String {
        game.cards.hands[0]
            .iter()
            .find(|held| {
                game.card_set.definition(held).is_some_and(|card| {
                    card.kind == CardKind::Occupation
                        && !card.effects.iter().any(|effect| {
                            matches!(
                                effect,
                                CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost { .. }
                            )
                        })
                })
            })
            .cloned()
            .expect("an occupation without an on-play choice must exist")
    }

    /// Builds a game like [`b028_game`], but seat 0's hand definitely
    /// contains `occupation_id` (its registry definition is pushed into
    /// the set when the 2-player pool projection left it out), so tests
    /// can isolate one specific occupation.
    fn b028_game_with_occupation(seed: u64, occupation_id: &str) -> Game {
        let mut set = card_set_for_game(2, true);
        assert!(
            set.definition("B028").is_some(),
            "B028 joins the pool through the per-card collection"
        );
        if set.definition(occupation_id).is_none() {
            let def = crate::cards::card_definition(occupation_id)
                .expect("the occupation exists in the default registry");
            set.definitions.push(def);
        }
        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "B028")
            .map(|card| card.id.clone())
            .collect();
        minors.sort();
        let mut occupations: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation && card.id != occupation_id)
            .map(|card| card.id.clone())
            .collect();
        occupations.sort();
        let mut hands = vec![Vec::new(); 2];
        hands[0].push("B028".to_owned());
        hands[0].extend(minors.iter().take(6).cloned());
        hands[0].push(occupation_id.to_owned());
        hands[0].extend(occupations.iter().take(6).cloned());
        hands[1].extend(minors.iter().skip(6).take(7).cloned());
        hands[1].extend(occupations.iter().skip(6).take(7).cloned());
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("game setup")
    }

    /// Seat 0's hand occupation ids, cloned so callers can then mutate the
    /// hand (the b025 post-setup hand-adjustment shape).
    fn seat0_occupations(game: &Game) -> Vec<String> {
        game.cards.hands[0]
            .iter()
            .filter(|id| {
                game.card_set
                    .definition(id)
                    .is_some_and(|card| card.kind == CardKind::Occupation)
            })
            .cloned()
            .collect()
    }

    /// Removes every seat-0 occupation except `keep` (`None` removes all):
    /// the gate tests need hands holding no occupation, or exactly one.
    /// Removed ids are parked in the undealt zone so the card location
    /// partition invariant (`validate_location_invariant`) still holds for
    /// later validated applies.
    fn remove_seat0_occupations(game: &mut Game, keep: Option<&str>) {
        let mut removals = seat0_occupations(game);
        if let Some(keep) = keep {
            removals.retain(|id| id.as_str() != keep);
        }
        game.cards.hands[0].retain(|id| !removals.contains(id));
        for id in &removals {
            if !game.cards.undealt.contains(id) {
                game.cards.undealt.push(id.clone());
            }
        }
    }

    /// Plays B028 at the Meeting Place (the printed 2-food cost is paid).
    /// Seat 0 is the start player, so seat 0 acts first; afterwards seat 1
    /// is the active player (the E015 harness flow).
    fn play_b028(game: &mut Game) {
        assert_eq!(game.public.active_player, 0, "seat 0 acts first");
        game.public.players[0].supply.set(Good::Food, 2);
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "B028".into(),
            },
        })
        .expect("B028 play succeeds");
        assert!(!game.has_pending(), "playing B028 raises no decision");
        assert_eq!(game.public.active_player, 1, "seat 1 moves next");
    }

    /// Seat-aware neutral filler that never touches the Forest, so the tests
    /// keep full control over the Forest stock. Seat 0 takes the permanent
    /// non-accumulation spaces; seat 1 avoids Forest (ClayPit/ReedBank
    /// instead). TravelingPlayers is 4-player only and MeetingPlace is
    /// single-use, so neither belongs in the list.
    fn fill_one(game: &mut Game) {
        let seat = game.public.active_player;
        let legal = game.legal_spaces();
        let preferred: &[Space] = if seat == 0 {
            &[Space::DayLaborer, Space::Fishing, Space::GrainSeeds]
        } else {
            &[
                Space::ClayPit,
                Space::ReedBank,
                Space::DayLaborer,
                Space::Fishing,
                Space::GrainSeeds,
            ]
        };
        let space = preferred
            .iter()
            .copied()
            .find(|space| legal.contains(space))
            .expect("neutral filler space");
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("filler placement is legal");
    }

    fn advance(game: &mut Game, target_round: u8) {
        let mut moves = 0;
        while game.public.round < target_round {
            moves += 1;
            assert!(moves < 240, "filler loop did not converge");
            fill_one(game);
        }
    }

    /// Makes seat 0 the actor (one neutral seat-1 placement unless seat 0
    /// already leads the round as start player) and then uses the Forest
    /// with an explicit standing stock (the accum_hetero_ops harness
    /// shape). Returns the payout delta so the assertions stay exact.
    fn owner_uses_forest(game: &mut Game, standing: u32) -> u32 {
        if game.public.active_player == 1 {
            fill_one(game);
        }
        assert_eq!(game.public.active_player, 0, "seat 0 acts again");
        game.public.accumulations.insert(Space::Forest, standing);
        let wood_before = game.public.players[0].supply.get(Good::Wood);
        game.apply_with_decisions(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("Forest use is legal");
        game.public.players[0].supply.get(Good::Wood) - wood_before
    }

    /// Spec case B028-free-occupation (data/bga-card-tests/B028.json):
    /// taking 3 wood from Forest, returning 2 wood onto Forest and playing
    /// 1 occupation without paying its occupation cost — net wood_delta +1,
    /// 2 wood waiting on the used space, the occupation in the played area,
    /// no food paid.
    #[test]
    fn b028_accept_returns_wood_and_plays_occupation_free() {
        let mut game = b028_game(7);
        play_b028(&mut game);
        let occupation = pick_plain_occupation(&game);
        let food_before = game.public.players[0].supply.get(Good::Food);

        assert_eq!(owner_uses_forest(&mut game, 3), 3, "Forest pays out 3 wood");
        let pending = game
            .pending
            .as_ref()
            .expect("B028 must pause with the forestry-studies offer")
            .clone();
        assert_eq!(pending.player, 0);
        assert_eq!(
            pending.kind,
            PendingKind::AfterWorkerPlaceWoodPlayOccupation {
                source_card: "B028".to_string(),
                trigger_space: Space::Forest,
            }
        );
        assert_eq!(
            game.public.players[0].supply.get(Good::Wood),
            3,
            "the wood stays in supply until the owner accepts"
        );

        let done = game
            .resolve_pending_and_resume(PendingResolution::AfterWorkerPlaceWoodPlayOccupation {
                detail: Some(Detail::PlayOccupation {
                    card_id: occupation.clone(),
                }),
            })
            .unwrap();
        assert_eq!(done, Transition::Completed);

        let owner = &game.public.players[0];
        assert_eq!(
            owner.supply.get(Good::Wood),
            1,
            "3 taken - 2 returned = net +1 wood"
        );
        assert_eq!(
            game.public.accumulations.get(&Space::Forest),
            Some(&2),
            "the returned 2 wood wait on the used space for the next visitor"
        );
        assert!(
            owner.played_cards.iter().any(|id| id == &occupation),
            "the chosen occupation entered the played area"
        );
        assert!(
            !game.cards.hands[0].iter().any(|id| id == &occupation),
            "the chosen occupation left the hand"
        );
        assert_eq!(
            owner.supply.get(Good::Food),
            food_before,
            "the free play pays no occupation cost"
        );
        assert!(!game.has_pending(), "the action completed after resolution");
    }

    /// Spec case B028-declined: the effect is optional; declining keeps all
    /// taken wood, leaves Forest without waiting goods and the occupation in
    /// hand.
    #[test]
    fn b028_declined_changes_nothing() {
        let mut game = b028_game(7);
        play_b028(&mut game);
        let occupation = pick_plain_occupation(&game);
        let food_before = game.public.players[0].supply.get(Good::Food);

        assert_eq!(owner_uses_forest(&mut game, 3), 3);
        let pending = game
            .pending
            .as_ref()
            .expect("B028 must pause with the forestry-studies offer")
            .clone();
        assert_eq!(
            pending.kind,
            PendingKind::AfterWorkerPlaceWoodPlayOccupation {
                source_card: "B028".to_string(),
                trigger_space: Space::Forest,
            }
        );

        let done = game
            .resolve_pending_and_resume(PendingResolution::AfterWorkerPlaceWoodPlayOccupation {
                detail: None,
            })
            .unwrap();
        assert_eq!(done, Transition::Completed);

        let owner = &game.public.players[0];
        assert_eq!(owner.supply.get(Good::Wood), 3, "all wood stays");
        assert!(
            game.public
                .space_extra_goods
                .get(&Space::Forest)
                .is_none_or(std::collections::BTreeMap::is_empty),
            "no wood waits on the used space"
        );
        assert!(
            game.cards.hands[0].iter().any(|id| id == &occupation),
            "the occupation stays in hand"
        );
        assert_eq!(owner.supply.get(Good::Food), food_before);
        assert!(!game.has_pending());
    }

    /// Spec case B028-other-wood-space: only the Forest accumulation space
    /// triggers B028; the Copse (with the additional action spaces enabled)
    /// pays out its wood but never opens the offer.
    #[test]
    fn b028_only_the_forest_triggers() {
        let mut game = b028_game_with(7, true);
        play_b028(&mut game);
        // play_b028 leaves seat 1 active; the Copse use below must come from
        // the B028 owner (seat 0), or the payout lands in the wrong supply.
        if game.public.active_player == 1 {
            fill_one(&mut game);
        }
        assert_eq!(game.public.active_player, 0, "seat 0 uses the Copse");

        game.public.accumulations.insert(Space::Copse, 2);
        let wood_before = game.public.players[0].supply.get(Good::Wood);
        game.apply(Action {
            space: Space::Copse,
            detail: Detail::None,
        })
        .expect("Copse use is legal with the additional spaces enabled");
        assert_eq!(
            game.public.players[0].supply.get(Good::Wood),
            wood_before + 2,
            "the Copse payout still happens"
        );
        assert!(
            !game.has_pending(),
            "Copse never triggers the forestry-studies offer"
        );
    }

    /// Spec case B028-insufficient-wood: with fewer than 2 wood in supply
    /// after taking Forest (a 1-wood stock), the owner cannot return 2 wood,
    /// so no offer opens and the taken wood stays.
    #[test]
    fn b028_insufficient_wood_never_offers() {
        let mut game = b028_game(7);
        play_b028(&mut game);

        assert_eq!(owner_uses_forest(&mut game, 1), 1, "Forest pays out 1 wood");
        assert!(
            !game.has_pending(),
            "fewer than 2 wood in supply must not open the offer"
        );
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 1);
    }

    /// The printed 「使うたびに」 (frequency `every_use`): after a declined
    /// offer in one round, the next Forest use in a later round opens the
    /// offer again and accepting then works.
    #[test]
    fn b028_offer_reopens_on_the_next_forest_use() {
        let mut game = b028_game(7);
        play_b028(&mut game);
        let occupation = pick_plain_occupation(&game);

        // Round 1: decline.
        assert_eq!(owner_uses_forest(&mut game, 3), 3);
        assert!(game.pending.is_some(), "the first use offers");
        game.resolve_pending_and_resume(PendingResolution::AfterWorkerPlaceWoodPlayOccupation {
            detail: None,
        })
        .unwrap();
        assert!(!game.has_pending());

        // Round 2: the offer reopens and accepting plays the occupation.
        advance(&mut game, 2);
        assert_eq!(game.public.active_player, 0, "the round reset seat 0");
        assert_eq!(owner_uses_forest(&mut game, 2), 2, "Forest pays out 2 wood");
        assert!(
            game.pending.is_some(),
            "the next Forest use offers again (every_use)"
        );
        let done = game
            .resolve_pending_and_resume(PendingResolution::AfterWorkerPlaceWoodPlayOccupation {
                detail: Some(Detail::PlayOccupation {
                    card_id: occupation.clone(),
                }),
            })
            .unwrap();
        assert_eq!(done, Transition::Completed);
        let owner = &game.public.players[0];
        assert_eq!(
            owner.supply.get(Good::Wood),
            3,
            "3 kept in round 1 + 2 taken - 2 returned"
        );
        assert!(
            owner.played_cards.iter().any(|id| id == &occupation),
            "the chosen occupation entered the played area"
        );
    }

    /// A non-owner's Forest use never opens the offer (the owner guard): the
    /// after-worker scan only walks the actor's played cards, and the
    /// explicit condition keeps that contract.
    #[test]
    fn b028_other_players_forest_use_never_offers() {
        let mut game = b028_game(7);
        play_b028(&mut game);
        assert_eq!(game.public.active_player, 1, "seat 1 is the actor now");
        game.public.accumulations.insert(Space::Forest, 2);
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("seat 1 Forest use is legal");
        assert!(
            !game.has_pending(),
            "a non-owner's Forest use must not open the offer"
        );
    }

    /// With no occupation left in hand, the offer never opens: the free
    /// play has nothing to play, so returning wood would buy nothing.
    #[test]
    fn b028_no_occupation_in_hand_never_offers() {
        let mut game = b028_game(7);
        play_b028(&mut game);
        remove_seat0_occupations(&mut game, None);
        assert!(
            seat0_occupations(&game).is_empty(),
            "fixture: seat 0 holds no occupation"
        );

        assert_eq!(owner_uses_forest(&mut game, 3), 3, "Forest pays out 3 wood");
        assert!(
            !game.has_pending(),
            "no occupation in hand must not open the offer"
        );
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 3);
    }

    /// E129 模倣者 needs a person on Day Laborer (WorkerOnSpace
    /// prerequisite). Holding only that occupation, with nobody on Day
    /// Laborer, the free play cannot be performed, so Forest use opens no
    /// offer.
    #[test]
    fn b028_unplayable_occupation_only_never_offers() {
        let mut game = b028_game_with_occupation(7, "E129");
        play_b028(&mut game);
        remove_seat0_occupations(&mut game, Some("E129"));
        assert_eq!(seat0_occupations(&game), vec!["E129".to_owned()]);

        assert_eq!(owner_uses_forest(&mut game, 3), 3, "Forest pays out 3 wood");
        assert!(
            !game.has_pending(),
            "an occupation whose prerequisite is unmet must not open the offer"
        );
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 3);
        assert!(game.cards.hands[0].iter().any(|id| id == "E129"));
    }

    /// The same E129-only hand offers once the owner has a person on Day
    /// Laborer: the gate's context carries the round's used spaces, and
    /// accepting returns 2 wood and plays E129 for free.
    #[test]
    fn b028_worker_on_space_occupation_offers_after_day_laborer() {
        let mut game = b028_game_with_occupation(7, "E129");
        play_b028(&mut game);
        remove_seat0_occupations(&mut game, Some("E129"));

        // Round 1 gives seat 0 only the Meeting Place turn plus one more,
        // so finish it first: in round 2 the start player (seat 0) takes
        // Day Laborer (E129's prerequisite) and uses Forest later in the
        // same round (WorkerOnSpace reads the current round's used
        // spaces, so both placements must share the round).
        advance(&mut game, 2);
        assert_eq!(game.public.active_player, 0, "the round reset seat 0");
        fill_one(&mut game);
        let food_before = game.public.players[0].supply.get(Good::Food);
        assert_eq!(owner_uses_forest(&mut game, 3), 3, "Forest pays out 3 wood");
        let pending = game
            .pending
            .as_ref()
            .expect("B028 must pause once E129 is playable")
            .clone();
        assert_eq!(
            pending.kind,
            PendingKind::AfterWorkerPlaceWoodPlayOccupation {
                source_card: "B028".to_string(),
                trigger_space: Space::Forest,
            }
        );

        let done = game
            .resolve_pending_and_resume(PendingResolution::AfterWorkerPlaceWoodPlayOccupation {
                detail: Some(Detail::PlayOccupation {
                    card_id: "E129".to_owned(),
                }),
            })
            .unwrap();
        assert_eq!(done, Transition::Completed);
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.get(Good::Wood), 1, "3 taken - 2 returned");
        assert_eq!(
            game.public.accumulations.get(&Space::Forest),
            Some(&2),
            "the returned 2 wood wait on Forest"
        );
        assert!(owner.played_cards.iter().any(|id| id == "E129"));
        assert_eq!(owner.supply.get(Good::Food), food_before);
        assert!(!game.has_pending());
    }

    /// E145 成金 doubles a chosen supply good when played in round ≤ 7.
    /// Through B028 that choice travels as `PlayOccupationChoice`:
    /// returning 2 wood plays E145 free and doubles the chosen clay.
    #[test]
    fn b028_choice_occupation_plays_free_via_choice_detail() {
        let mut game = b028_game_with_occupation(7, "E145");
        play_b028(&mut game);
        remove_seat0_occupations(&mut game, Some("E145"));
        game.public.players[0].supply.set(Good::Clay, 3);
        let food_before = game.public.players[0].supply.get(Good::Food);

        assert_eq!(owner_uses_forest(&mut game, 3), 3, "Forest pays out 3 wood");
        assert!(game.has_pending(), "the choice occupation is playable free");
        let done = game
            .resolve_pending_and_resume(PendingResolution::AfterWorkerPlaceWoodPlayOccupation {
                detail: Some(Detail::PlayOccupationChoice {
                    card_id: "E145".to_owned(),
                    option: 0,
                }),
            })
            .unwrap();
        assert_eq!(done, Transition::Completed);
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.get(Good::Wood), 1, "3 taken - 2 returned");
        assert_eq!(owner.supply.get(Good::Clay), 6, "E145 doubles the chosen clay");
        assert_eq!(
            game.public.accumulations.get(&Space::Forest),
            Some(&2),
            "the returned 2 wood wait on Forest"
        );
        assert!(owner.played_cards.iter().any(|id| id == "E145"));
        assert_eq!(
            owner.supply.get(Good::Food),
            food_before,
            "the free play pays no occupation cost"
        );
        assert!(!game.has_pending());
    }

    /// The definition keeps the printed cost/points and the single
    /// Forest-only trigger space (spec review notes: Copse and Grove never
    /// trigger it).
    #[test]
    fn b028_definition_shape_matches_the_printed_card() {
        let def = card_definition();
        assert_eq!(def.id, "B028");
        assert_eq!(def.kind, CardKind::MinorImprovement);
        assert_eq!(def.cost, vec![(Good::Food, 2)]);
        assert_eq!(def.points, 0);
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            def.effects,
            vec![CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation {
                spaces: vec![Space::Forest],
            }],
            "exactly one effect: the Forest-only wood-return offer"
        );
    }
}
