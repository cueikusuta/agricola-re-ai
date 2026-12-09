//! Reusable scenario test harness for Agricola: Revised Edition cards.
//!
//! Provides a fluent builder (`Scenario`) to construct an initial game state
//! (player resources, farmyard layout, pastures, hands, played cards, round,
//! revealed round cards, occupied spaces), apply real engine actions (including
//! multi-turn sequences, optional pending decisions, harvest with custom
//! `FeedingPlan`, and end-game scoring), and inspect the resulting state.

#![allow(dead_code)]

use agricola_re_ai::cards::{
    card_set_for_game, card_set_full_catalog, update_card_points_on_play, CardDefinition,
    CardEffect, CardKind, CardSet, PassiveRule,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::{FeedingPlan, HarvestDetailPolicy};
use agricola_re_ai::model::{
    pasture_border, Animal, Config, Crop, FirstRenovationStoneDiscount, Game, Good, House,
    Improvement, Observation, Pasture, Player, RoundCard, Space, Tile,
};
use agricola_re_ai::pending::{PendingResolution, Transition};
use agricola_re_ai::score::{score_with_cards, Score};

/// Harvest policy that injects a per-player `FeedingPlan` (defaulting to
/// `FeedingPlan::default()` for players not explicitly configured).
pub struct ScenarioHarvestPolicy {
    pub plans: Vec<FeedingPlan>,
}

impl HarvestDetailPolicy for ScenarioHarvestPolicy {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        self.plans.get(obs.player_id).cloned().unwrap_or_default()
    }
}

/// Reusable end-to-end card scenario builder and driver.
pub struct Scenario {
    pub game: Game,
}

impl Scenario {
    /// Build a game with the experimental card pool for `players` (2..=4).
    pub fn new(players: usize) -> Self {
        Self::with_seed(players, 42)
    }

    /// Build a game with the experimental card pool and an explicit RNG seed.
    pub fn with_seed(players: usize, seed: u64) -> Self {
        Self::with_card_set(players, seed, card_set_for_game(players, true))
    }

    /// Build a game with the full implemented card catalog regardless of player
    /// count eligibility (useful for negative / boundary tests such as 2p checks).
    pub fn with_full_catalog(players: usize) -> Self {
        Self::with_card_set(players, 42, card_set_full_catalog())
    }

    /// Build a game with the experimental pool plus extra card definitions
    /// (e.g. `verified_exchange_cards()` for A036 / D009).
    pub fn with_extra_cards(players: usize, extra: Vec<CardDefinition>) -> Self {
        let mut set = card_set_for_game(players, true);
        for def in extra {
            if set.definition(&def.id).is_none() {
                set.definitions.push(def);
            }
        }
        Self::with_card_set(players, 42, set)
    }

    /// Build a game from an explicit `CardSet`, pinning player 0 as active/start player.
    pub fn with_card_set(players: usize, seed: u64, set: CardSet) -> Self {
        let mut game = Game::with_cards(
            Config {
                players,
                seed,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("card scenario game setup");
        game.public.active_player = 0;
        game.public.start_player = 0;
        Self { game }
    }

    /// Advance the round number and reveal enough round cards to match `round`.
    pub fn set_round(&mut self, round: u8) -> &mut Self {
        assert!((1..=14).contains(&round));
        while self.game.public.revealed.len() < round as usize {
            let next = self.game.hidden_round_deck.remove(0);
            self.game.public.revealed.push(next);
        }
        self.game.public.round = round;
        self
    }

    /// Ensure `card` is revealed as a playable round space (swapping from the
    /// hidden round deck if it is not yet revealed).
    pub fn reveal_round_card(&mut self, card: RoundCard) -> &mut Self {
        if !self.game.public.revealed.contains(&card) {
            let pos = self
                .game
                .hidden_round_deck
                .iter()
                .position(|&c| c == card)
                .unwrap_or_else(|| panic!("{card:?} not found in hidden_round_deck"));
            let swapped = self.game.public.revealed[0];
            self.game.public.revealed[0] = card;
            self.game.hidden_round_deck[pos] = swapped;
        }
        self
    }

    /// Set a single good in `player`'s supply.
    pub fn set_good(&mut self, player: usize, good: Good, amount: u32) -> &mut Self {
        self.game.public.players[player].supply.set(good, amount);
        self
    }

    /// Set `player`'s house material.
    pub fn set_house(&mut self, player: usize, house: House) -> &mut Self {
        self.game.public.players[player].house = house;
        self
    }

    /// Rebuild `player`'s farm with `total` rooms at cells `0..total` (clearing
    /// other tiles first).
    pub fn set_rooms(&mut self, player: usize, total: usize) -> &mut Self {
        assert!((2..=15).contains(&total));
        let p = &mut self.game.public.players[player];
        for cell in &mut p.farm {
            cell.tile = Tile::Empty;
        }
        for cell in p.farm.iter_mut().take(total) {
            cell.tile = Tile::Room;
        }
        self
    }

    /// Place rooms at exact 3x5 farmyard cell indices (clearing other rooms).
    pub fn set_room_cells(&mut self, player: usize, cells: &[usize]) -> &mut Self {
        let p = &mut self.game.public.players[player];
        for cell in &mut p.farm {
            if matches!(cell.tile, Tile::Room) {
                cell.tile = Tile::Empty;
            }
        }
        for &idx in cells {
            p.farm[idx].tile = Tile::Room;
        }
        self
    }

    /// Set `player`'s family size and work quota for the current round.
    pub fn set_family(&mut self, player: usize, family: u8) -> &mut Self {
        self.game.public.players[player].family = family;
        self.game.public.work_quota[player] = family;
        self
    }

    /// Place a field at `cell` (empty if `crop` is `None`, or planted with `(crop, count)`).
    pub fn set_field(
        &mut self,
        player: usize,
        cell: usize,
        crop: Option<(Crop, u32)>,
    ) -> &mut Self {
        self.game.public.players[player].farm[cell].tile = match crop {
            None => Tile::Field {
                crop: None,
                remaining: 0,
            },
            Some((c, n)) => Tile::Field {
                crop: Some(c),
                remaining: n as u8,
            },
        };
        self
    }

    /// Overwrite the animal quantity of a pasture that is already in
    /// `player`'s pasture list (test-only helper for over-capacity checks).
    pub fn player_pastures_set_quantity_for_test(
        &mut self,
        player: usize,
        pasture_id: u8,
        quantity: u32,
    ) -> &mut Self {
        let p = &mut self.game.public.players[player];
        if let Some(pasture) = p.pastures.iter_mut().find(|q| q.id == pasture_id) {
            pasture.quantity = quantity;
        }
        self
    }

    /// Place a stable at `cell`.
    pub fn set_stable(&mut self, player: usize, cell: usize) -> &mut Self {
        self.game.public.players[player].farm[cell].stable = true;
        self
    }

    /// Add a fenced pasture to `player` (updates `pastures` and `fences` perimeter).
    pub fn add_pasture(
        &mut self,
        player: usize,
        id: u8,
        cells: Vec<usize>,
        animal: Option<Animal>,
        quantity: u32,
    ) -> &mut Self {
        let p = &mut self.game.public.players[player];
        for &c in &cells {
            p.farm[c].tile = Tile::Pasture { id };
        }
        p.fences.extend(pasture_border(&cells));
        p.pastures.push(Pasture {
            id,
            cells,
            animal,
            quantity,
        });
        self
    }

    /// Add a major improvement to `player` (removing it from the public market if present).
    pub fn add_major(&mut self, player: usize, imp: Improvement) -> &mut Self {
        if let Some(pos) = self
            .game
            .public
            .improvement_market
            .iter()
            .position(|&i| i == imp)
        {
            self.game.public.improvement_market.remove(pos);
        }
        self.game.public.players[player].improvements.push(imp);
        self
    }

    /// Ensure `card_id` is in `player`'s hand (moving it from another hand or `undealt`
    /// to preserve the one-zone-per-card invariant).
    pub fn give_hand_card(&mut self, player: usize, card_id: &str) -> &mut Self {
        if self.game.cards.hands[player].iter().any(|id| id == card_id) {
            return self;
        }
        self.remove_card_from_zones(card_id);
        self.game.cards.hands[player].push(card_id.to_string());
        self
    }

    /// Place `card_id` directly into `player`'s played area, applying any passive
    /// rules and printed card points while preserving card-zone invariants.
    pub fn place_played_card(&mut self, player: usize, card_id: &str) -> &mut Self {
        self.remove_card_from_zones(card_id);
        let def = self
            .game
            .card_set
            .definition(card_id)
            .unwrap_or_else(|| panic!("{card_id} not present in card_set"))
            .clone();
        let p = &mut self.game.public.players[player];
        p.played_cards.push(card_id.to_string());
        update_card_points_on_play(p, def.points).expect("card points update");
        for effect in &def.effects {
            if let CardEffect::Passive { rule } = effect {
                apply_passive_to_player(p, rule);
            }
        }
        self
    }

    /// Place `count` real occupations from the deck into `player`'s played area
    /// (excluding `exclude_ids`) so prerequisite checks see genuine played occupations.
    pub fn add_played_occupations(
        &mut self,
        player: usize,
        count: usize,
        exclude_ids: &[&str],
    ) -> &mut Self {
        let mut added = 0;
        let candidates: Vec<String> = self
            .game
            .card_set
            .definitions
            .iter()
            .filter(|d| d.kind == CardKind::Occupation)
            .filter(|d| !exclude_ids.contains(&d.id.as_str()))
            .filter(|d| d.effects.is_empty() || d.points == 0)
            .map(|d| d.id.clone())
            .collect();
        for cid in candidates {
            if added >= count {
                break;
            }
            if self.card_is_in_any_played(&cid) {
                continue;
            }
            self.remove_card_from_zones(&cid);
            let pts = self
                .game
                .card_set
                .definition(&cid)
                .map(|d| d.points)
                .unwrap_or(0);
            let p = &mut self.game.public.players[player];
            p.played_cards.push(cid);
            update_card_points_on_play(p, pts).expect("card points update");
            added += 1;
        }
        assert_eq!(added, count, "could not find {count} occupations to place");
        self
    }

    /// Place `count` real minor improvements into `player`'s played area.
    pub fn add_played_minors(
        &mut self,
        player: usize,
        count: usize,
        exclude_ids: &[&str],
    ) -> &mut Self {
        let mut added = 0;
        let candidates: Vec<String> = self
            .game
            .card_set
            .definitions
            .iter()
            .filter(|d| d.kind == CardKind::MinorImprovement)
            .filter(|d| !exclude_ids.contains(&d.id.as_str()))
            .map(|d| d.id.clone())
            .collect();
        for cid in candidates {
            if added >= count {
                break;
            }
            if self.card_is_in_any_played(&cid) {
                continue;
            }
            self.remove_card_from_zones(&cid);
            let pts = self
                .game
                .card_set
                .definition(&cid)
                .map(|d| d.points)
                .unwrap_or(0);
            let p = &mut self.game.public.players[player];
            p.played_cards.push(cid);
            update_card_points_on_play(p, pts).expect("card points update");
            added += 1;
        }
        assert_eq!(
            added, count,
            "could not find {count} minor improvements to place"
        );
        self
    }

    fn card_is_in_any_played(&self, card_id: &str) -> bool {
        self.game
            .public
            .players
            .iter()
            .any(|p| p.played_cards.iter().any(|id| id == card_id))
    }

    fn remove_card_from_zones(&mut self, card_id: &str) {
        for hand in &mut self.game.cards.hands {
            if let Some(pos) = hand.iter().position(|id| id == card_id) {
                hand.remove(pos);
                return;
            }
        }
        if let Some(pos) = self.game.cards.undealt.iter().position(|id| id == card_id) {
            self.game.cards.undealt.remove(pos);
            return;
        }
        for p in &mut self.game.public.players {
            if let Some(pos) = p.played_cards.iter().position(|id| id == card_id) {
                p.played_cards.remove(pos);
                return;
            }
        }
    }

    /// Set the number of stable animals standing on one farm cell (used by
    /// cards that count "animals in stables" or "pastures holding animals").
    pub fn set_stable_animal(
        &mut self,
        player: usize,
        cell: usize,
        animal: Option<Animal>,
    ) -> &mut Self {
        self.game.public.players[player].farm[cell].stable_animal = animal;
        self
    }

    /// Put `good` on a played card held by `player` (the card-counter storage
    /// that `TakeGoodsFromCard` / `GainPerGoodsOnCard` read).
    pub fn set_goods_on_card(
        &mut self,
        player: usize,
        card_id: &str,
        good: Good,
        amount: u32,
    ) -> &mut Self {
        self.game.public.players[player]
            .card_goods_on_card
            .entry(card_id.to_owned())
            .or_default()
            .insert(good, amount);
        self
    }

    /// Number of `good` stacked on a played card held by `player`.
    pub fn goods_on_card(&self, player: usize, card_id: &str, good: Good) -> u32 {
        self.game.public.players[player]
            .card_goods_on_card
            .get(card_id)
            .and_then(|m| m.get(&good))
            .copied()
            .unwrap_or(0)
    }

    /// Apply a worker action through the real engine.
    pub fn apply(&mut self, space: Space, detail: Detail) -> Result<(), String> {
        self.game.apply(Action { space, detail })
    }

    /// Apply a worker action, panicking with context on error.
    pub fn must_apply(&mut self, space: Space, detail: Detail) -> &mut Self {
        let actor = self.game.public.active_player;
        self.game
            .apply(Action { space, detail })
            .unwrap_or_else(|e| panic!("apply {space:?} by P{actor} failed: {e}"));
        self
    }

    // NOTE: the pre-rollback harness also exposed `apply_with_decisions`
    // (Game::apply_with_decisions). The PR #548 rollback removed that engine
    // entry point from main, so scenario tests reach pauses through the
    // current public surface instead: `card_events::dispatch_after_worker`
    // against the scenario's own game state, then `resolve_pending` after
    // stamping `state_hash_before` (the ch03 / C142 idiom).

    /// Resolve a paused `PendingDecision` and resume execution.
    pub fn resolve_pending(&mut self, resolution: PendingResolution) -> Result<Transition, String> {
        self.game.resolve_pending_and_resume(resolution)
    }

    /// Apply a worker action using a custom harvest feeding policy.
    pub fn apply_with_feeding(
        &mut self,
        space: Space,
        detail: Detail,
        plans: Vec<FeedingPlan>,
    ) -> Result<(), String> {
        let policy = ScenarioHarvestPolicy { plans };
        self.game
            .apply_with_harvest_policy(Action { space, detail }, &policy)
    }

    /// Play an occupation from the active player's hand via `Space::Lessons`.
    pub fn play_occupation(&mut self, card_id: &str) -> Result<(), String> {
        self.apply(
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: card_id.to_string(),
            },
        )
    }

    /// Play a minor improvement from the active player's hand via `Space::MeetingPlace`.
    pub fn play_minor(&mut self, card_id: &str) -> Result<(), String> {
        self.apply(
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: card_id.to_string(),
            },
        )
    }

    /// Finish the current round's remaining worker placements using harmless
    /// resource spaces, running end-of-work-phase, harvest (if this is a harvest
    /// round) with `plans`, and advancing to the next round.
    pub fn finish_round_with_feeding(&mut self, plans: Vec<FeedingPlan>) -> &mut Self {
        let start_round = self.game.public.round;
        let policy = ScenarioHarvestPolicy { plans };
        let fallback_spaces = [
            Space::DayLaborer,
            Space::Fishing,
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
            Space::MeetingPlace,
            Space::Copse,
            Space::Grove,
            Space::Hollow,
            Space::TravelingPlayers,
            Space::WesternQuarry,
            Space::EasternQuarry,
            Space::VegetableSeeds,
        ];
        let mut steps = 0;
        while self.game.public.round == start_round && !self.game.public.finished {
            steps += 1;
            assert!(steps <= 20, "finish_round exceeded 20 placements");
            let mut placed = false;
            for &sp in &fallback_spaces {
                if self.game.public.used.contains(&sp) {
                    continue;
                }
                if self
                    .game
                    .apply_with_harvest_policy(
                        Action {
                            space: sp,
                            detail: Detail::None,
                        },
                        &policy,
                    )
                    .is_ok()
                {
                    placed = true;
                    break;
                }
            }
            assert!(
                placed,
                "could not find a legal fallback space to finish round {start_round}"
            );
        }
        self
    }

    /// Finish the current round using default feeding plans.
    pub fn finish_round(&mut self) -> &mut Self {
        self.finish_round_with_feeding(vec![])
    }

    /// Compute full end-game score including played card bonuses.
    pub fn score(&self, player: usize) -> Score {
        score_with_cards(&self.game.public.players[player], &self.game.card_set)
    }

    pub fn player(&self, idx: usize) -> &Player {
        &self.game.public.players[idx]
    }

    pub fn hand(&self, idx: usize) -> &[String] {
        &self.game.cards.hands[idx]
    }

    pub fn good(&self, player: usize, good: Good) -> u32 {
        self.game.public.players[player].supply.get(good)
    }

    /// Play `card_id` directly through `card_events::dispatch_play` using this
    /// scenario's current round, players, hands, and card set.
    pub fn dispatch_play_card(&mut self, player: usize, card_id: &str) -> Result<(), String> {
        let mut budget = 100u32;
        let mut per_round = std::collections::BTreeMap::new();
        let fired = std::collections::BTreeSet::new();
        let mut accum = std::collections::BTreeMap::new();
        let card_accum = std::collections::BTreeMap::new();
        let mut pending = None;
        agricola_re_ai::card_events::dispatch_play(
            &self.game.card_set,
            player,
            card_id,
            0,
            &mut self.game.cards,
            &mut self.game.public.players,
            &mut self.game.public.improvement_market,
            &mut per_round,
            self.game.public.round,
            &fired,
            &mut budget,
            &mut accum,
            &card_accum,
            &mut pending,
            false,
        )
        .map(|_| ())
    }
}

fn apply_passive_to_player(player: &mut Player, rule: &PassiveRule) {
    match rule {
        PassiveRule::PastureCapacity(n) => player.pasture_capacity_bonus += n,
        PassiveRule::FenceWoodDiscount(n) => player.free_fence_wood += n,
        PassiveRule::ImprovementWoodDiscount(n) => player.improvement_wood_discount += n,
        PassiveRule::WoodenRoomCost(n) => player.wooden_room_cost = Some(*n),
        PassiveRule::RoomCost(n) => player.room_material_cost = Some(*n),
        PassiveRule::MajorStoneDiscountByRooms => player.major_stone_discount_by_rooms = true,
        PassiveRule::StoneDiscount(n) => player.stone_cost_discount += n,
        PassiveRule::HousingSpace(n) => player.extra_housing += n,
        PassiveRule::FirstRenovationStoneDiscount {
            min_wooden_rooms,
            discount,
            direct_to_stone,
        } => {
            player.first_renovation_stone = Some(FirstRenovationStoneDiscount {
                min_wooden_rooms: *min_wooden_rooms,
                discount: *discount,
                direct_to_stone: *direct_to_stone,
            });
        }
        PassiveRule::RenovationReedDiscount(n) => player.renovation_reed_discount += n,
        PassiveRule::SleepingCornerWishForChildren => player.has_sleeping_corner = true,
        PassiveRule::HomekeeperRoomCapacity => player.has_homekeeper = true,
        PassiveRule::ConservatorWoodToStone => player.has_conservator = true,
        _ => {}
    }
}
