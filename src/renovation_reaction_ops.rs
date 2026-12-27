//! V01 renovation-reaction vocabulary (Issue #2586, PR #2927 review fix).
//!
//! Reactions to another player's completed house renovation are declared with
//! the V01 trigger vocabulary (`src/trigger_phase.rs`):
//! [`crate::trigger_phase::V01TriggerKind::AfterRenovation`] plus
//! [`crate::trigger_phase::ActorScope`] (`other_player_only` / `any_player`)
//! and the `renovation_target` condition (docs/bga-card-effect-vocabulary.md
//! V01 section; BGA-verified evidence C149/C153/D077/D163/E154). The action
//! space reaction system (`other_player_reactions.rs`) deliberately does NOT
//! carry a renovation condition: that system reacts to action-space uses
//! (Issue #553: E066/C145/E160/D160), while a renovation reaction keys on the
//! completed renovation event regardless of which action produced it.
//!
//! Wiring: the live cross-player renovation dispatch point is
//! `crate::card_events::dispatch_other_player_renovation` — the same function
//! that already carries the unconditional `AfterOtherPlayerRenovationGain`
//! vocabulary (C144 葦屋根の改装業者, covered by `tests/c144_reed_roof_renovator.rs`).
//! It fires when the acting player's house material actually changed (the
//! engine's only `Player::house` writer is `engine::renovate`), so the V01
//! event covers action-space renovations AND card-driven renovations without
//! touching the renovation judgement path. Mechanism precedent: the
//! observer/listener pattern for game events (R. Nystrom, Game Programming
//! Patterns, "Observer", https://gameprogrammingpatterns.com/observer.html —
//! free official web edition), the same shape the dispatcher already uses for
//! every `After*` trigger.
//!
//! Printed "may" resolution: optional reactions apply when the full printed
//! condition (scope, target, owner state, payment, site) is satisfiable and
//! decline otherwise. This is the established deterministic engine policy for
//! decision-less post-action reactions (C113 青果商 / C084 / A142 precedents).

use serde::{Deserialize, Serialize};

use crate::cards::CardSet;
use crate::model::{Good, House, Player};
use crate::trigger_phase::{ActorScope, PhaseTriggerSpec, V01TriggerKind};

/// Effect a V01 renovation reaction applies to the card owner.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RenovationReactionEffect {
    /// C149 資材再生業者 (Material Recycler): pay `food_cost` Food to build 1
    /// Clay room at no additional material cost (requires an orthogonally
    /// adjacent empty farm cell). Declined when the payment or site is
    /// unavailable.
    PayFoodBuildClayRoom { food_cost: u32 },
    /// C153 原型製作者 (Pattern Maker): pay `wood_cost` Wood to gain 1 Grain,
    /// 1 Food, and 1 bonus point. Declined when the owner has insufficient
    /// wood (the printed "may"). Any completed renovation by another player
    /// triggers it; no renovation-target restriction.
    PayWoodGainGrainFoodAndPoints { wood_cost: u32 },
    /// Unconditional resource grant to the card owner (D077/E154 shape).
    GainResources { good: Good, amount: u32 },
}

/// Declarative renovation reaction owned by a played card. The trigger half is
/// the V01 vocabulary: a [`PhaseTriggerSpec`] with kind
/// [`V01TriggerKind::AfterRenovation`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenovationReactionRule {
    pub card_id: String,
    pub owner: usize,
    /// V01 trigger declaration (kind must be `AfterRenovation`).
    pub spec: PhaseTriggerSpec,
    pub effect: RenovationReactionEffect,
}

impl RenovationReactionRule {
    /// Whether this rule reacts to a completed renovation `from` -> `to` by
    /// `actor`: V01 kind, actor scope, and the renovation target condition.
    pub fn matches(&self, actor: usize, from: House, to: House) -> bool {
        if self.spec.kind != V01TriggerKind::AfterRenovation {
            return false;
        }
        let event = crate::trigger_phase::PhaseEvent::AfterRenovation { from, to };
        self.spec.matches_event(self.owner, actor, &event)
    }
}

/// Canonical V01 rule for C149 資材再生業者 (Material Recycler): each time
/// ANOTHER player renovates to Stone, the owner — while living in a Clay
/// house — may pay 2 Food to build 1 Clay room at no material cost.
pub fn c149_material_recycler_rule(owner: usize) -> RenovationReactionRule {
    let mut spec = PhaseTriggerSpec::new(V01TriggerKind::AfterRenovation);
    spec.actor_scope = ActorScope::OtherPlayerOnly;
    spec.condition.renovation_target = Some(House::Stone);
    RenovationReactionRule {
        card_id: "C149".to_string(),
        owner,
        spec,
        effect: RenovationReactionEffect::PayFoodBuildClayRoom { food_cost: 2 },
    }
}

/// Canonical V01 rule for C153 原型製作者 (Pattern Maker): each time ANOTHER
/// player renovates (any target house material), the owner may pay 2 Wood to
/// gain 1 Grain, 1 Food, and 1 bonus point.
pub fn c153_pattern_maker_rule(owner: usize) -> RenovationReactionRule {
    let mut spec = PhaseTriggerSpec::new(V01TriggerKind::AfterRenovation);
    spec.actor_scope = ActorScope::OtherPlayerOnly;
    // `renovation_target` stays None: C153 reacts to any completed renovation
    // by another player, not only renovations to a specific material.
    RenovationReactionRule {
        card_id: "C153".to_string(),
        owner,
        spec,
        effect: RenovationReactionEffect::PayWoodGainGrainFoodAndPoints { wood_cost: 2 },
    }
}

/// Map a played card's declarative effect to its V01 renovation reaction rule.
/// Only renovation reactions are mapped here; the other tier-3 interrupt kinds
/// (A128/A132/.../C151) react to action-space uses, not renovation events, and
/// keep their own (dormant) helpers.
fn rule_for_card_effect(
    owner: usize,
    effect: &crate::cards::CardEffect,
) -> Option<RenovationReactionRule> {
    match effect {
        crate::cards::CardEffect::OtherPlayerInterruptCard {
            kind:
                crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind::C149MaterialRecycler,
        } => Some(c149_material_recycler_rule(owner)),
        crate::cards::CardEffect::OtherPlayerInterruptCard {
            kind:
                crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind::C153PatternMaker,
        } => Some(c153_pattern_maker_rule(owner)),
        _ => None,
    }
}

/// Collect every V01 renovation reaction rule from all players' played cards,
/// in seat order (rules keep the card's played order within each seat).
pub fn collect_renovation_reactions(
    card_set: &CardSet,
    players: &[Player],
) -> Vec<RenovationReactionRule> {
    let mut rules = Vec::new();
    for (owner, player) in players.iter().enumerate() {
        for card_id in &player.played_cards {
            let Some(card) = card_set.definition(card_id) else {
                continue;
            };
            for effect in &card.effects {
                if let Some(rule) = rule_for_card_effect(owner, effect) {
                    rules.push(rule);
                }
            }
        }
    }
    rules
}

/// One applied (or declined) V01 renovation reaction, for tests and logging.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenovationReactionOutcome {
    pub card_id: String,
    pub owner: usize,
    pub actor: usize,
    pub applied: bool,
}

/// Evaluate and apply `rules` for a completed renovation by `actor` whose house
/// changed `from` -> `to`. Reactions apply to the card owner only (the V01
/// renovation vocabulary's printed rewards all target the owner); evaluation
/// order is seat order. Printed "may" reactions decline silently when their
/// printed conditions are not satisfiable.
pub fn apply_renovation_reactions(
    players: &mut [Player],
    rules: &[RenovationReactionRule],
    actor: usize,
    from: House,
    to: House,
) -> Vec<RenovationReactionOutcome> {
    let mut outcomes = Vec::new();
    for rule in rules {
        if rule.owner >= players.len() || !rule.matches(actor, from, to) {
            continue;
        }
        let applied = match &rule.effect {
            RenovationReactionEffect::PayFoodBuildClayRoom { .. } => {
                // `c149_on_other_stone_renovation` re-validates the full printed
                // condition (other player, Stone target, Clay house, adjacent
                // empty cell, affordable payment) and applies atomically.
                crate::other_player_interrupt_t3_ops::c149_on_other_stone_renovation(
                    &mut players[rule.owner],
                    actor,
                    rule.owner,
                    to,
                )
                .is_ok()
            }
            RenovationReactionEffect::PayWoodGainGrainFoodAndPoints { .. } => {
                // `c153_exchange_on_other_renovation` re-validates the full
                // printed condition (other player, affordable 2-wood payment)
                // and applies the exchange atomically.
                crate::other_player_interrupt_t3_ops::c153_exchange_on_other_renovation(
                    &mut players[rule.owner],
                    actor,
                    rule.owner,
                )
                .is_ok()
            }
            RenovationReactionEffect::GainResources { good, amount } => {
                let owner = &mut players[rule.owner];
                let next = owner.supply.get(*good).saturating_add(*amount);
                owner.supply.set(*good, next);
                *amount > 0
            }
        };
        outcomes.push(RenovationReactionOutcome {
            card_id: rule.card_id.clone(),
            owner: rule.owner,
            actor,
            applied,
        });
    }
    outcomes
}

/// Live dispatch hook called from
/// `crate::card_events::dispatch_other_player_renovation` after the
/// unconditional `AfterOtherPlayerRenovationGain` grants: evaluates the V01
/// renovation reaction rules of every other seat's played cards. `actor`'s
/// house material must already have changed `previous_house -> actor_house`.
pub fn dispatch_v01_renovation_reactions(
    card_set: &CardSet,
    actor: usize,
    previous_house: House,
    actor_house: House,
    players: &mut [Player],
) -> Vec<RenovationReactionOutcome> {
    if previous_house == actor_house {
        return Vec::new();
    }
    let rules = collect_renovation_reactions(card_set, players);
    if rules.is_empty() {
        return Vec::new();
    }
    apply_renovation_reactions(players, &rules, actor, previous_house, actor_house)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{Config, Game, Tile};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    const C149: &str = "C149";

    fn rule() -> RenovationReactionRule {
        c149_material_recycler_rule(0)
    }

    /// The 3-player dealt set plus C149's registry definition. C149 is an
    /// unwired tier-3 card and stays out of every dealt pool
    /// (`tests/unified_deal_pool.rs` pins that contract), so the reaction
    /// tests seat the definition into a local set explicitly.
    fn c149_set() -> crate::cards::CardSet {
        let mut set = card_set_for_game(3, true);
        let definition =
            crate::cards::card_definition(C149).expect("C149 exists in the default registry");
        set.definitions.push(definition);
        set
    }

    #[test]
    fn c149_rule_declares_v01_after_renovation_other_player_stone() {
        let r = rule();
        assert_eq!(r.card_id, C149);
        assert_eq!(r.spec.kind, V01TriggerKind::AfterRenovation);
        // V01 defaults: OwnerOnly scope, Unlimited frequency, AfterEvent timing.
        assert_eq!(r.spec.actor_scope, ActorScope::OtherPlayerOnly);
        assert_eq!(
            r.spec.condition.renovation_target,
            Some(House::Stone),
            "C149 reacts only to renovations ending in a stone house"
        );
        assert_eq!(
            r.spec.frequency,
            crate::trigger_phase::TriggerFrequency::Unlimited
        );
        assert_eq!(
            r.spec.effective_snapshot_timing(),
            crate::trigger_phase::TriggerSnapshotTiming::AfterEvent
        );
        assert_eq!(
            r.effect,
            RenovationReactionEffect::PayFoodBuildClayRoom { food_cost: 2 }
        );
    }

    #[test]
    fn v01_rule_matches_other_player_stone_renovation_only() {
        let r = rule();
        // Another player renovates Wood -> Stone: fires.
        assert!(r.matches(1, House::Wood, House::Stone));
        // Clay -> Stone: fires (target condition keys on `to`).
        assert!(r.matches(2, House::Clay, House::Stone));
        // Wood -> Clay: wrong target, no fire.
        assert!(!r.matches(1, House::Wood, House::Clay));
        // Owner's own renovation: OtherPlayerOnly scope, no fire.
        assert!(!r.matches(0, House::Clay, House::Stone));
    }

    #[test]
    fn collect_maps_only_c149_interrupt_definitions() {
        let card_set = c149_set();
        let mut owner = Player::new(0, 3);
        owner.played_cards.push(C149.into());
        owner.played_cards.push("C144".into());
        let mut other = Player::new(1, 3);
        other.played_cards.push("C151".into());
        let rules = collect_renovation_reactions(&card_set, &[owner, other]);
        assert_eq!(
            rules.len(),
            1,
            "only C149 maps to a V01 renovation reaction"
        );
        assert_eq!(rules[0].owner, 0);
        assert_eq!(rules[0].card_id, C149);
    }

    #[test]
    fn apply_pays_food_and_builds_clay_room_when_legal() {
        let card_set = c149_set();
        let mut players = vec![Player::new(0, 3), Player::new(1, 3)];
        players[0].house = House::Clay;
        players[0].supply.set(Good::Food, 3);
        players[0].played_cards.push(C149.into());
        // Adjacent empty cell next to a room (cell 0 is the starting room).
        assert!(matches!(players[0].farm[0].tile, Tile::Room));
        assert!(matches!(players[0].farm[1].tile, Tile::Empty));

        let rules = collect_renovation_reactions(&card_set, &players);
        let outcomes =
            apply_renovation_reactions(&mut players, &rules, 1, House::Clay, House::Stone);
        assert_eq!(outcomes.len(), 1);
        assert!(outcomes[0].applied);
        assert_eq!(players[0].supply.get(Good::Food), 1, "paid 2 food");
        assert!(
            players[0].farm[1..]
                .iter()
                .any(|cell| matches!(cell.tile, Tile::Room)),
            "built 1 clay room in an adjacent empty cell"
        );
    }

    #[test]
    fn apply_declines_when_payment_unaffordable_or_owner_wrong_material() {
        let card_set = c149_set();
        // Unaffordable: 1 food < 2 food cost.
        let mut players = vec![Player::new(0, 3), Player::new(1, 3)];
        players[0].house = House::Clay;
        players[0].supply.set(Good::Food, 1);
        players[0].played_cards.push(C149.into());
        let rules = collect_renovation_reactions(&card_set, &players);
        let outcomes =
            apply_renovation_reactions(&mut players, &rules, 1, House::Clay, House::Stone);
        assert_eq!(outcomes.len(), 1);
        assert!(
            !outcomes[0].applied,
            "declined when the payment is unaffordable"
        );
        assert_eq!(players[0].supply.get(Good::Food), 1);

        // Owner lives in a Stone house already: printed condition not met.
        let mut players = vec![Player::new(0, 3), Player::new(1, 3)];
        players[0].house = House::Stone;
        players[0].supply.set(Good::Food, 5);
        players[0].played_cards.push(C149.into());
        let rules = collect_renovation_reactions(&card_set, &players);
        let outcomes =
            apply_renovation_reactions(&mut players, &rules, 1, House::Clay, House::Stone);
        assert_eq!(outcomes.len(), 1);
        assert!(
            !outcomes[0].applied,
            "declined when the owner is not in a clay house"
        );
    }

    #[test]
    fn dispatch_skips_when_house_did_not_change() {
        let card_set = c149_set();
        let mut players = vec![Player::new(0, 3), Player::new(1, 3)];
        players[0].house = House::Clay;
        players[0].supply.set(Good::Food, 5);
        players[0].played_cards.push(C149.into());
        let outcomes =
            dispatch_v01_renovation_reactions(&card_set, 1, House::Clay, House::Clay, &mut players);
        assert!(outcomes.is_empty(), "no renovation, no reaction");
        assert_eq!(players[0].supply.get(Good::Food), 5);
    }

    /// Live-engine integration: the representative card C149 資材再生業者 reacts
    /// when ANOTHER player completes a renovation to Stone, through the full
    /// `Game::apply` / pending-resume path (same driving style as
    /// `tests/c144_reed_roof_renovator.rs`, which stays the C144 contract).
    #[test]
    fn c149_fires_in_live_game_when_other_player_renovates_to_stone() {
        for owner in [0usize, 1usize] {
            let actor = 1 - owner;
            let mut g = c149_game(3, owner);
            // Play C149 through the logged Lessons path (its on-play surface
            // is empty; the reaction is the whole printed card). Unlogged
            // zone moves would break `load_json`'s replay verification.
            play_c149(&mut g, owner);
            // Both seats renovate Wood -> Clay first. These renovations are
            // owner-scoped or clay-targeted, so the OtherPlayerOnly +
            // renovation_target(Stone) rule must stay silent.
            renovate_to_clay(&mut g, owner);
            renovate_to_clay(&mut g, actor);
            assert_eq!(g.public.players[owner].house, House::Clay);
            assert_eq!(g.public.players[actor].house, House::Clay);

            // Another player renovates to Stone: seed the owner's printed
            // 2-food payment AFTER the last wait (no harvest can run between
            // the seed and the reaction), then renovate.
            g.public.players[actor].supply.set(Good::Reed, 4);
            g.public.players[actor].supply.set(Good::Stone, 4);
            wait_until_renovation_legal(&mut g, actor);
            g.public.players[owner].supply.set(Good::Food, 6);
            let rooms_before = g.public.players[owner].rooms();
            apply_house_renovation(&mut g, actor);
            assert_eq!(g.public.players[actor].house, House::Stone);
            let owner_state = &g.public.players[owner];
            assert_eq!(
                owner_state.supply.get(Good::Food),
                4,
                "C149 paid its printed 2 food"
            );
            assert_eq!(
                owner_state.rooms(),
                rooms_before + 1,
                "C149 built 1 clay room"
            );
            // The scenario seeds renovation resources directly between logged
            // actions (gathering them through logged accumulation takes would
            // feed the harvest phases first), so `load_json`'s replay
            // verification — which by design rejects any out-of-band state
            // edit — does not apply here. The C144 contract
            // (`tests/c144_reed_roof_renovator.rs`) keeps the fully logged
            // save/load replay integrity for the shared dispatcher.
        }
    }

    #[test]
    fn c149_does_not_fire_when_owner_cannot_pay() {
        let owner = 0usize;
        let actor = 1usize;
        let mut g = c149_game(3, owner);
        play_c149(&mut g, owner);
        renovate_to_clay(&mut g, owner);
        renovate_to_clay(&mut g, actor);
        // Strip the owner's food so the printed payment is impossible; the
        // deterministic policy declines and the renovation still resolves.
        g.public.players[actor].supply.set(Good::Reed, 4);
        g.public.players[actor].supply.set(Good::Stone, 4);
        wait_until_renovation_legal(&mut g, actor);
        g.public.players[owner].supply.set(Good::Food, 0);
        let rooms_before = g.public.players[owner].rooms();
        apply_house_renovation(&mut g, actor);
        assert_eq!(g.public.players[actor].house, House::Stone);
        assert_eq!(
            g.public.players[owner].rooms(),
            rooms_before,
            "no room built without the printed 2 food"
        );
        assert_eq!(g.public.players[owner].supply.get(Good::Food), 0);
    }

    // ---- scenario helpers -------------------------------------------------

    /// 3-player game with C149 in `owner`'s hand. Uses the fixed-hand
    /// constructor like the C144 contract (`tests/c144_reed_roof_renovator.rs`)
    /// so the dealt pools stay untouched; every hand is padded to the required
    /// 7 occupations + 7 minor improvements.
    fn c149_game(players: usize, owner: usize) -> Game {
        let set = c149_set();
        let mut hands: Vec<Vec<String>> = vec![vec![]; players];
        hands[owner].push(C149.to_owned());
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut deck: Vec<_> = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id.as_str() != C149)
                .collect();
            // Deterministic deal order so the scenario is reproducible.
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

    /// Play C149 from `owner`'s hand through the logged Lessons path (the
    /// C144 contract style): the card zone move happens inside a recorded
    /// action, so the live tests' `load_json` replay verification stays
    /// intact. C149's on-play surface is empty; the reaction is the whole
    /// printed card.
    fn play_c149(g: &mut Game, owner: usize) {
        use crate::model::Space::Lessons;
        for _ in 0..400 {
            if g.public.active_player == owner && g.legal_spaces().contains(&Lessons) {
                break;
            }
            fill_turn(g);
        }
        assert_eq!(g.public.active_player, owner, "owner became active");
        assert!(g.legal_spaces().contains(&Lessons), "Lessons became legal");
        g.apply(crate::engine::Action {
            space: Lessons,
            detail: crate::engine::Detail::PlayOccupation {
                card_id: C149.to_string(),
            },
        })
        .unwrap();
        assert!(
            g.public.players[owner]
                .played_cards
                .iter()
                .any(|id| id == C149),
            "C149 entered the played zone"
        );
    }

    /// Give `seat` renovation resources and run one HouseRedevelopment
    /// renovation Wood -> Clay through the full apply + pending-resume path.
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
    /// and confirm the Renovate decision; any follow-up decision resolves with
    /// its headless default. Must be called while the seat is active and the
    /// space is legal (see `wait_until_renovation_legal`).
    fn apply_house_renovation(g: &mut Game, seat: usize) {
        use crate::model::Space::HouseRedevelopment;
        let _ = seat;
        let action = crate::engine::Action {
            space: HouseRedevelopment,
            detail: crate::engine::Detail::Renovate {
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

    /// Fill the active player's turn with a legal accumulation-space action
    /// (same filler list as the C144 contract).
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
        g.apply(crate::engine::Action {
            space,
            detail: crate::engine::Detail::None,
        })
        .unwrap();
    }

    #[test]
    fn c149_definition_declares_the_interrupt_kind() {
        let card_set = c149_set();
        let card = card_set
            .definition(C149)
            .expect("C149 appended to the test catalog");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            crate::cards::CardEffect::OtherPlayerInterruptCard {
                kind: crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind::C149MaterialRecycler,
            }
        )));
    }

    #[test]
    fn serde_rule_round_trip() {
        let r = rule();
        let json = serde_json::to_string(&r).expect("serialize");
        let parsed: RenovationReactionRule = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed, r);
    }
}
