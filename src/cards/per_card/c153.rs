// C153 原型製作者 (Pattern Maker) - per-card definition (Issue #3272).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-specs/C153.json, review.status bga_checked):
//   他のプレイヤーが改築するたび、自分の木材2を粒食1・食料1・ボーナス点1と
//   交換できる。（任意）
// Each time another player renovates, you can exchange exactly 2 wood for
// 1 grain, 1 food, and 1 bonus point. Optional (decision owner = owner).
//
// Cost: none. Points: 0. Post-play: played_area.
// Eligibility per spec: 4 players only (metadata; the engine has no
// player-count gate on the reaction itself).
//
// Timing/mechanism: spec trigger `after_renovation`, condition `other_player_only`,
// optional, frequency every_use, duration permanent, snapshot after_event.
// Implemented as a V01 renovation reaction
// (`src/renovation_reaction_ops`): `V01TriggerKind::AfterRenovation` +
// `ActorScope::OtherPlayerOnly` with no `renovation_target`, resolving through
// `c153_exchange_on_other_renovation` (pay exactly 2 Wood; gain 1 Grain, 1 Food,
// 1 bonus point; declined atomically when the owner has fewer than 2 Wood).
// The card is unwired tier-3 (`OtherPlayerInterruptCard` != A142CordMaker), so
// it stays out of dealt pools (`registry::has_unwired_gameplay_effect`) and is
// seated into a test game explicitly, same as C149.
//
// Test contract: data/bga-card-tests/C153.json (C153-normal, effect_only).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};

/// Returns the CardDefinition for C153 原型製作者 (Pattern Maker).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C153".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OtherPlayerInterruptCard {
            kind: crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind::C153PatternMaker,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_c_cards, CardEffect, CardKind,
        CardSet, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, House, Player};
    use crate::pending::{PendingKind, PendingResolution, Transition};
    use crate::registry::build_default_registry;
    use crate::renovation_reaction_ops::{
        apply_renovation_reactions, collect_renovation_reactions, c153_pattern_maker_rule,
        RenovationReactionEffect, RenovationReactionRule,
    };
    use crate::trigger_phase::{
        ActorScope, TriggerFrequency, TriggerSnapshotTiming, V01TriggerKind,
    };

    const C153: &str = "C153";

    fn c153_set() -> CardSet {
        let mut set = card_set_for_game(3, true);
        set.definitions.push(card_definition());
        set
    }

    // ---- definition contract ---------------------------------------------

    #[test]
    fn c153_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, C153);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "no cost");
        assert_eq!(definition.points, 0);
        assert_eq!(
            definition.effects,
            vec![CardEffect::OtherPlayerInterruptCard {
                kind: crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind::C153PatternMaker,
            }]
        );
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
    }

    #[test]
    fn c153_is_collected_by_the_generated_per_card_registration() {
        assert!(
            all_per_card_definitions().iter().any(|card| card.id == C153),
            "auto-collected by build.rs from src/cards/per_card/c153.rs"
        );
        assert!(
            verified_band_c_cards().iter().any(|card| card.id == C153),
            "chained into verified_band_c_cards (C-prefixed per-card ids)"
        );
        let registry = build_default_registry().expect("default registry must build");
        assert!(
            registry.card_id(C153).is_some(),
            "present in the default registry catalog"
        );
        // Unwired tier-3 (OtherPlayerInterruptCard != A142CordMaker): stays out
        // of dealt pools, same as C149/C167. Seated explicitly in tests instead.
        assert!(
            card_set_for_game(3, true)
                .definition(C153)
                .is_none(),
            "not in the 3-player deal pool (unwired)"
        );
    }

    // ---- V01 rule contract ----------------------------------------------

    #[test]
    fn c153_rule_declares_v01_after_renovation_other_player_any_target() {
        let r = c153_pattern_maker_rule(0);
        assert_eq!(r.card_id, C153);
        assert_eq!(r.spec.kind, V01TriggerKind::AfterRenovation);
        assert_eq!(r.spec.actor_scope, ActorScope::OtherPlayerOnly);
        assert_eq!(
            r.spec.condition.renovation_target,
            None,
            "no renovation-target restriction: any material qualifies"
        );
        assert_eq!(r.spec.frequency, TriggerFrequency::Unlimited);
        assert_eq!(
            r.spec.effective_snapshot_timing(),
            TriggerSnapshotTiming::AfterEvent
        );
        assert_eq!(
            r.effect,
            RenovationReactionEffect::PayWoodGainGrainFoodAndPoints { wood_cost: 2 }
        );
    }

    #[test]
    fn v01_rule_matches_other_player_renovation_of_any_material() {
        let r = c153_pattern_maker_rule(0);
        // Another player renovates: Wood->Clay, Clay->Stone, Wood->Stone all fire.
        assert!(r.matches(1, House::Wood, House::Clay));
        assert!(r.matches(1, House::Clay, House::Stone));
        assert!(r.matches(2, House::Wood, House::Stone));
        // Owner's own renovation: OtherPlayerOnly scope, no fire.
        assert!(!r.matches(0, House::Wood, House::Clay));
        assert!(!r.matches(0, House::Clay, House::Stone));
    }

    // ---- reaction application -------------------------------------------

    #[test]
    fn apply_pays_wood_and_gains_grain_food_points_when_affordable() {
        let card_set = c153_set();
        let mut players = vec![Player::new(0, 3), Player::new(1, 3)];
        players[0].supply.set(Good::Wood, 2);
        players[0].played_cards.push(C153.to_string());
        let owner_before = players[0].supply.clone();
        let bonus_before = players[0].bonus_points;

        let rules = collect_renovation_reactions(&card_set, &players);
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].card_id, C153);
        assert_eq!(rules[0].owner, 0);

        let outcomes = apply_renovation_reactions(&mut players, &rules, 1, House::Wood, House::Clay);
        assert_eq!(outcomes.len(), 1);
        assert!(outcomes[0].applied, "the optional exchange is taken");
        let owner = &players[0];
        assert_eq!(
            owner.supply.get(Good::Wood),
            owner_before.get(Good::Wood) - 2,
            "paid exactly 2 wood"
        );
        assert_eq!(
            owner.supply.get(Good::Grain),
            owner_before.get(Good::Grain) + 1,
            "gained 1 grain"
        );
        assert_eq!(
            owner.supply.get(Good::Food),
            owner_before.get(Good::Food) + 1,
            "gained 1 food"
        );
        assert_eq!(owner.bonus_points, bonus_before + 1, "gained 1 bonus point");
    }

    #[test]
    fn apply_declines_when_owner_has_insufficient_wood() {
        let card_set = c153_set();
        // Exactly 1 wood: short of the printed 2-wood cost.
        let mut players = vec![Player::new(0, 3), Player::new(1, 3)];
        players[0].supply.set(Good::Wood, 1);
        players[0].played_cards.push(C153.to_string());
        let owner_before = players[0].supply.clone();
        let bonus_before = players[0].bonus_points;

        let rules = collect_renovation_reactions(&card_set, &players);
        let outcomes = apply_renovation_reactions(&mut players, &rules, 1, House::Wood, House::Clay);
        assert_eq!(outcomes.len(), 1);
        assert!(!outcomes[0].applied, "declined when the owner cannot pay");
        let owner = &players[0];
        assert_eq!(
            owner.supply.get(Good::Wood),
            owner_before.get(Good::Wood),
            "no wood paid"
        );
        assert_eq!(
            owner.supply.get(Good::Grain),
            owner_before.get(Good::Grain),
            "no grain on decline"
        );
        assert_eq!(
            owner.supply.get(Good::Food),
            owner_before.get(Good::Food),
            "no food on decline"
        );
        assert_eq!(owner.bonus_points, bonus_before, "no bonus point on decline");
    }

    #[test]
    fn apply_does_not_fire_for_the_owners_own_renovation() {
        let card_set = c153_set();
        let mut players = vec![Player::new(0, 3), Player::new(1, 3)];
        players[0].supply.set(Good::Wood, 2);
        players[0].played_cards.push(C153.to_string());
        let owner_before = players[0].supply.clone();
        let bonus_before = players[0].bonus_points;

        let rules = collect_renovation_reactions(&card_set, &players);
        assert_eq!(rules.len(), 1, "C153 maps to exactly one reaction rule");
        let outcomes =
            apply_renovation_reactions(&mut players, &rules, 0, House::Wood, House::Clay);
        assert!(
            outcomes.is_empty(),
            "OtherPlayerOnly scope blocks self-renovation: no outcome"
        );
        assert_eq!(
            players[0].supply.get(Good::Wood),
            owner_before.get(Good::Wood)
        );
        assert_eq!(
            players[0].supply.get(Good::Grain),
            owner_before.get(Good::Grain)
        );
        assert_eq!(
            players[0].supply.get(Good::Food),
            owner_before.get(Good::Food)
        );
        assert_eq!(players[0].bonus_points, bonus_before);
    }

    // ---- live-engine integration ----------------------------------------

    /// 3-player game with C153 in `owner`'s hand. Fixed hands padded to the
    /// required 7 occupations + 7 minor improvements so the dealt pools stay
    /// untouched (same driving style as `tests/c144_reed_roof_renovator.rs` and
    /// the C149 live tests in `src/renovation_reaction_ops.rs`).
    fn c153_game(players: usize, owner: usize) -> Game {
        let set = c153_set();
        let mut hands: Vec<Vec<String>> = vec![vec![]; players];
        hands[owner].push(C153.to_owned());
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut deck: Vec<_> = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != C153)
                .collect();
            deck.sort_by(|a, b| a.id.cmp(&b.id));
            let mut deck = deck.into_iter();
            for hand in hands.iter_mut() {
                let fixed = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(deck.by_ref().take(7 - fixed).map(|card| card.id.clone()));
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players,
                seed: 7,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .unwrap()
    }

    /// Play C153 from `owner`'s hand through the logged Lessons action.
    fn play_c153(g: &mut Game, owner: usize) {
        use crate::model::Space::Lessons;
        for _ in 0..400 {
            if g.public.active_player == owner && g.legal_spaces().contains(&Lessons) {
                break;
            }
            fill_turn(g);
        }
        assert_eq!(g.public.active_player, owner, "owner became active");
        assert!(g.legal_spaces().contains(&Lessons), "Lessons became legal");
        g.apply(Action {
            space: Lessons,
            detail: Detail::PlayOccupation {
                card_id: C153.to_string(),
            },
        })
        .unwrap();
        assert!(
            g.public.players[owner]
                .played_cards
                .iter()
                .any(|id| id == C153),
            "C153 entered the played zone"
        );
    }

    /// Give `seat` the resources for a Wood -> Clay renovation and run it
    /// through the full `apply` + pending-resume path.
    fn renovate_to_clay(g: &mut Game, seat: usize) {
        g.public.players[seat].supply.set(Good::Reed, 4);
        g.public.players[seat].supply.set(Good::Clay, 4);
        wait_until_renovation_legal(g, seat);
        apply_house_renovation(g, seat);
        assert_eq!(g.public.players[seat].house, House::Clay);
    }

    /// Fill turns until `seat` is active and HouseRedevelopment is legal.
    fn wait_until_renovation_legal(g: &mut Game, seat: usize) {
        use crate::model::Space::HouseRedevelopment;
        for _ in 0..400 {
            if g.public.active_player == seat && g.legal_spaces().contains(&HouseRedevelopment) {
                break;
            }
            fill_turn(g);
        }
        assert_eq!(g.public.active_player, seat, "seat became active");
        assert!(
            g.legal_spaces().contains(&HouseRedevelopment),
            "HouseRedevelopment became legal"
        );
    }

    /// Apply the printed HouseRedevelopment renovation for the active `seat`
    /// and resolve any follow-up decisions with their headless defaults.
    fn apply_house_renovation(g: &mut Game, seat: usize) {
        use crate::model::Space::HouseRedevelopment;
        let _ = seat;
        let action = Action {
            space: HouseRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        };
        match g.apply_with_decisions(action).unwrap() {
            Transition::Completed => {}
            Transition::Paused(pending) => {
                let resolution = match pending.kind {
                    PendingKind::Renovate { .. } => {
                        Some(PendingResolution::Renovate { confirmed: true })
                    }
                    _ => pending.kind.default_resolution(),
                }
                .expect("renovation decision is resolvable");
                resolve_chain(g, resolution);
            }
        }
    }

    fn resolve_chain(g: &mut Game, first: PendingResolution) {
        let mut resolution = Some(first);
        for _ in 0..16 {
            let Some(res) = resolution.take() else {
                return;
            };
            match g.resolve_pending_and_resume(res).unwrap() {
                Transition::Completed => return,
                Transition::Paused(pending) => {
                    resolution = pending.kind.default_resolution();
                    if resolution.is_none() {
                        panic!(
                            "renovation chain paused on an undecidable step: {:?}",
                            pending.kind
                        );
                    }
                }
            }
        }
        panic!("renovation chain did not converge");
    }

    /// Fill the active player's turn with a legal accumulation-space action.
    fn fill_turn(g: &mut Game) {
        use crate::model::Space::*;
        let legal = g.legal_spaces();
        let space = [
            Fishing,
            DayLaborer,
            GrainSeeds,
            Hollow,
            TravelingPlayers,
            Grove,
            Copse,
            Forest,
            ClayPit,
            ReedBank,
            WesternQuarry,
            EasternQuarry,
        ]
        .into_iter()
        .find(|space| legal.contains(space))
        .expect("a legal filler space exists");
        g.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }

    #[test]
    fn c153_fires_in_live_game_when_other_player_renovates() {
        let owner = 0usize;
        let actor = 1usize;
        let mut g = c153_game(3, owner);
        play_c153(&mut g, owner);

        // Another player renovates Wood -> Clay: C153 has no target
        // restriction, so the exchange fires. Seed the actor's renovation
        // resources, then the owner's printed 2-wood payment right before
        // the renovation resolves.
        g.public.players[actor].supply.set(Good::Reed, 4);
        g.public.players[actor].supply.set(Good::Clay, 4);
        wait_until_renovation_legal(&mut g, actor);
        g.public.players[owner].supply.set(Good::Wood, 2);
        let snap = g.public.players[owner].supply.clone();
        let bonus_before = g.public.players[owner].bonus_points;
        apply_house_renovation(&mut g, actor);
        assert_eq!(g.public.players[actor].house, House::Clay);
        let owner_state = &g.public.players[owner];
        assert_eq!(
            owner_state.supply.get(Good::Wood),
            snap.get(Good::Wood) - 2,
            "paid exactly 2 wood"
        );
        assert_eq!(
            owner_state.supply.get(Good::Grain),
            snap.get(Good::Grain) + 1,
            "gained 1 grain"
        );
        assert_eq!(
            owner_state.supply.get(Good::Food),
            snap.get(Good::Food) + 1,
            "gained 1 food"
        );
        assert_eq!(
            owner_state.bonus_points,
            bonus_before + 1,
            "gained 1 bonus point"
        );
        g.validate().expect("valid state after the exchange");
    }

    #[test]
    fn c153_declines_when_owner_has_insufficient_wood_in_live_game() {
        let owner = 0usize;
        let actor = 1usize;
        let mut g = c153_game(3, owner);
        play_c153(&mut g, owner);

        // Owner has no wood: the optional exchange declines, but the actor's
        // renovation still completes.
        g.public.players[actor].supply.set(Good::Reed, 4);
        g.public.players[actor].supply.set(Good::Clay, 4);
        wait_until_renovation_legal(&mut g, actor);
        g.public.players[owner].supply.set(Good::Wood, 0);
        let snap = g.public.players[owner].supply.clone();
        let bonus_before = g.public.players[owner].bonus_points;
        apply_house_renovation(&mut g, actor);
        assert_eq!(g.public.players[actor].house, House::Clay);
        let owner_state = &g.public.players[owner];
        assert_eq!(
            owner_state.supply.get(Good::Wood),
            snap.get(Good::Wood),
            "no wood paid on decline"
        );
        assert_eq!(
            owner_state.supply.get(Good::Grain),
            snap.get(Good::Grain),
            "no grain on decline"
        );
        assert_eq!(
            owner_state.supply.get(Good::Food),
            snap.get(Good::Food),
            "no food on decline"
        );
        assert_eq!(
            owner_state.bonus_points,
            bonus_before,
            "no bonus point on decline"
        );
        g.validate().expect("valid state after the declined exchange");
    }

    #[test]
    fn serde_rule_round_trip() {
        let r = c153_pattern_maker_rule(0);
        let json = serde_json::to_string(&r).expect("serialize");
        let parsed: RenovationReactionRule = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed, r);
    }

    #[test]
    fn c153_definition_round_trips_through_card_set_validation() {
        let set = c153_set();
        set.validate(3).expect("3-player card set with C153 is valid");
    }
}
