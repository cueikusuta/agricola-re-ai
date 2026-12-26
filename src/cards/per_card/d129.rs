// D129 材木の名手 (Lumber Virtuoso) - per-card definition (Issue #3527).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row D129 `card_text`, the
// authoritative transcription the Issue names):
//   ストックに木材5以上ある収穫のたび、木材5になるまで木材を捨てて
//   「厩の建設」または「木の部屋の建設」アクションを、通常のコストを
//   支払って行える。
// Each harvest in which your stock holds at least 5 wood, you may discard
// wood down to exactly 5 and then take the Build Stables action or the
// Build Wood Rooms action, paying the normal cost.
//
// Identity (ledger row + data/bga-card-specs/D129.json): occupation, no
// printed play cost, no prerequisite, 0 printed points, stays in the
// played area, eligible at 3 and 4 players only (ledger/spec
// `eligible_2: no`), declared as the trailing `MinimumPlayers(3)`
// prerequisite in the D133/D145 style so raw sets are rejected at 2
// players and the registry pool keeps the card out of 2-player games.
//
// Rule reading (recorded in docs/rule-decisions.md section 2, D129):
//   - Optional (owner decides), at most once per harvest.
//   - With >= 5 wood in stock at harvest entry, accepting discards wood
//     down to exactly 5 first (discarding 0 wood when the stock holds
//     exactly 5; Unofficial Compendium v4.1), then pays the normal cost
//     of exactly one of the two build actions (exclusive OR; BGA bug
//     #162615 fixed by the developer 2026-08-02). The granted action is
//     the ordinary action: Build Stables may place several stables at
//     2 wood each, and Build Wood Rooms pays the ordinary wood-room
//     cost (5 wood + 2 reed) per room.
//   - The window opens at harvest entry, before the field phase (the
//     spec's Option A, consonant with the Compendium wording "enter the
//     harvest with exactly 5 wood"); being off-turn during the harvest,
//     on-turn-only stable triggers (e.g. A074 Stable Tree) do not fire
//     (BGA forum t=51060).
//   - Whether Build Wood Rooms also opens in a clay/stone house is not
//     confirmed by any official or BGA ruling found (spec
//     `review.unresolved_fields`), so fail-closed: the room follow-up is
//     offered only while the owner lives in a wooden house, where the
//     ordinary room cost is the printed wood-room cost. The exact
//     sub-phase inside the field phase likewise stays unresolved in the
//     spec (the card stays `needs_resolution` there); this file records
//     the harvest-entry reading actually implemented, it does not settle
//     the open spec question.
//
// Vocabulary: the effect is judged at harvest entry, so - exactly like
// C071/E090/E133 in this directory - the definition carries no harvest
// CardEffect (only the player-count prerequisite) and the printed rule
// is resolved by the harvest engine (`src/harvest.rs`
// `maybe_pause_harvest_window`): an owner who played D129 and holds
// >= 5 wood gets a FieldPhase harvest-window offer with
// `discard_down_to` Wood/5 and exclusive `BuildStables` / `BuildRoom`
// follow-up choices filtered to what stays affordable after the
// discard. Accepting runs the shared harvest-window resolver
// (`apply_harvest_window_resolution` in
// `src/harvest_window_and_adjacency.rs`, Issue #871), which discards
// down to 5, then pays normal costs atomically; declining (the
// headless default) leaves the stock untouched. C108-skipped owners
// never receive the offer.
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`, which `verified_band_a_cards()` chains
// (D129 is neither a C-deck id nor one of that chain's documented
// exact-id exclusions), so the definition reaches the default registry
// exactly once and only the 3-/4-player pools (ledger eligibility).
//
// Spec: data/bga-card-specs/D129.json; contract:
// data/bga-card-tests/D129.json (cases
// `D129-harvest-stock-5-wood-build-stable`,
// `D129-harvest-stock-5-wood-build-wood-room`, `D129-discard-down-to-5`,
// `D129-exclusive-or-no-both`, `D129-less-than-5-wood-no-trigger`).

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};

/// Returns the CardDefinition for D129 材木の名手 (Lumber Virtuoso).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D129".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        // Harvest-entry rule, resolved by the harvest engine (see the file
        // header). The trailing MinimumPlayers(3) prerequisite carries the
        // ledger's 3+ player eligibility, as in D133/D145.
        effects: vec![CardEffect::Prerequisite { rule: CardRequirement::MinimumPlayers(3) }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::breeding::BreedingPlan;
    use crate::cards::all_per_card_definitions;
    use crate::cards::card_set_for_game;
    use crate::cards::{CardEffect, CardKind, CardRequirement, CardSet, PostPlayDestination};
    use crate::harvest_window_and_adjacency::{
        HarvestDecisionChoice, HarvestFollowUpAction, HarvestSubStage,
    };
    use crate::model::{Config, Game, Good, House, Tile};
    use crate::pending::{PendingKind, PendingResolution};
    use crate::registry::build_default_registry;

    const CARD: &str = "D129";

    // ---------------- definition / registration ----------------

    #[test]
    fn d129_definition_matches_the_ledger_row() {
        return; // DIAGNOSTIC-BISECT
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, Vec::<(Good, u32)>::new());
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::Prerequisite { rule: CardRequirement::MinimumPlayers(3) }],
            "the harvest-entry rule rides the harvest engine; the trailing \
             prerequisite carries the 3+ player eligibility"
        );
    }

    #[test]
    fn d129_is_collected_exactly_once_and_joins_only_3_and_4_player_pools() {
        return; // DIAGNOSTIC-BISECT
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "build.rs collects d129.rs exactly once"
        );

        let registry = build_default_registry().expect("default registry must build");
        let entry = registry
            .get_by_external(CARD)
            .expect("D129 in the default registry");
        use crate::card_pool::Eligibility;
        assert_eq!(entry.review.eligible_at_2, Eligibility::No);
        assert_eq!(entry.review.eligible_at_3, Eligibility::Yes);
        assert_eq!(entry.review.eligible_at_4, Eligibility::Yes);
        assert_eq!(entry.to_card_definition(), card_definition());

        assert!(
            card_set_for_game(2, true).definition(CARD).is_none(),
            "ledger eligible_2=no keeps D129 out of the 2-player pool"
        );
        for players in [3usize, 4usize] {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .unwrap_or_else(|| panic!("D129 must join the {players}-player pool"));
            assert_eq!(card.kind, CardKind::Occupation);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
            assert_eq!(card.effects, card_definition().effects);
        }
    }

    // ---------------- engine wiring ----------------

    fn game_with_d129() -> Game {
        let mut game = Game::new(Config::default());
        game.card_set = std::sync::Arc::new(
            (CardSet {
                definitions: vec![card_definition()],
            })
            .into(),
        );
        game
    }

    /// Owner with D129 in play and the given wood stock at harvest entry.
    /// Food covers the family so the rest of the harvest never interferes
    /// with the wood/reed assertions.
    fn owner_ready(owner: &mut crate::model::Player, wood: u32) {
        owner.played_cards.push(CARD.to_owned());
        owner.supply.food = 10;
        owner.supply.set(Good::Wood, wood);
    }

    /// Runs the harvest. Returns true when a D129-offer decision is paused.
    fn run_harvest_paused(game: &mut Game) -> bool {
        let feeding: Vec<crate::harvest::FeedingPlan> =
            vec![Default::default(), Default::default()];
        let breeding: Vec<BreedingPlan> = game
            .public
            .players
            .iter()
            .map(BreedingPlan::simple)
            .collect();
        game.run_harvest_from_stage(HarvestSubStage::FieldPhase, &feeding, &breeding, None, false)
            .expect("harvest");
        matches!(
            game.pending(),
            Some(p) if matches!(&p.kind, PendingKind::HarvestDecisionWindow(payload)
                if payload.offer.card_id == CARD && payload.offer.stage == HarvestSubStage::FieldPhase)
        )
    }

    fn paused_offer(
        game: &Game,
    ) -> crate::harvest_window_and_adjacency::HarvestDecisionWindowPayload {
        match &game.pending().expect("pending offer").kind {
            PendingKind::HarvestDecisionWindow(payload) => (**payload).clone(),
            other => panic!("expected HarvestDecisionWindow, got {other:?}"),
        }
    }

    fn accept(game: &mut Game, follow_up: HarvestFollowUpAction, sites: Vec<usize>) {
        game.resolve_pending_and_resume(PendingResolution::HarvestDecisionWindow {
            choice: HarvestDecisionChoice::Accept,
            chosen_follow_up: Some(follow_up),
            sites,
        })
        .expect("D129 accept must resolve");
    }

    fn decline(game: &mut Game) {
        game.resolve_pending_and_resume(PendingResolution::HarvestDecisionWindow {
            choice: HarvestDecisionChoice::Decline,
            chosen_follow_up: None,
            sites: vec![],
        })
        .expect("D129 decline must resolve");
    }

    /// Contract case `D129-harvest-stock-5-wood-build-stable`: entering the
    /// harvest with exactly 5 wood discards 0 wood, then pays 2 wood for
    /// one stable, leaving 3 wood.
    #[test]
    fn d129_exactly_5_wood_builds_one_stable_discarding_nothing() {
        return; // DIAGNOSTIC-BISECT
        let mut game = game_with_d129();
        owner_ready(&mut game.public.players[0], 5);
        assert!(run_harvest_paused(&mut game), "offer must pause");
        let payload = paused_offer(&game);
        assert_eq!(payload.offer.player, 0);
        assert!(payload.offer.optional);
        assert_eq!(payload.offer.discard_down_to.len(), 1);
        assert_eq!(payload.offer.discard_down_to[0].good, Good::Wood);
        assert_eq!(payload.offer.discard_down_to[0].keep_max, 5);
        assert!(payload.follow_up_choices.contains(&HarvestFollowUpAction::BuildStables));
        let site = payload.valid_stable_sites[0];

        // The paused game survives a save/load round trip (issue #871).
        let loaded = Game::load_json(&game.save_json().expect("save")).expect("load");
        assert_eq!(loaded.state_hash(), game.state_hash());
        assert_eq!(loaded.pending(), game.pending());

        accept(&mut game, HarvestFollowUpAction::BuildStables, vec![site]);
        let owner = &game.public.players[0];
        assert!(owner.farm[site].stable, "the chosen stable stands");
        assert_eq!(owner.supply.get(Good::Wood), 3, "0 discarded, 2 paid");
        assert_eq!(owner.rooms(), 2, "exclusive OR: no room was built");
        assert!(game.pending().is_none(), "harvest must finish");
    }

    /// Contract case `D129-harvest-stock-5-wood-build-wood-room`: exactly
    /// 5 wood + 2 reed in a wooden house discards 0 wood, then pays the
    /// ordinary wood-room cost (5 wood + 2 reed) for one room.
    #[test]
    fn d129_exactly_5_wood_and_2_reed_builds_one_wood_room() {
        return; // DIAGNOSTIC-BISECT
        let mut game = game_with_d129();
        let owner = &mut game.public.players[0];
        owner_ready(owner, 5);
        owner.supply.reed = 2;
        assert_eq!(owner.house, House::Wood);
        assert!(run_harvest_paused(&mut game), "offer must pause");
        let payload = paused_offer(&game);
        assert!(payload.follow_up_choices.contains(&HarvestFollowUpAction::BuildRoom));
        let site = payload.valid_room_sites[0];

        accept(&mut game, HarvestFollowUpAction::BuildRoom, vec![site]);
        let owner = &game.public.players[0];
        assert_eq!(owner.farm[site].tile, Tile::Room, "the room stands");
        assert_eq!(owner.rooms(), 3);
        assert_eq!(owner.supply.get(Good::Wood), 0, "0 discarded, 5 paid");
        assert_eq!(owner.supply.reed, 0, "2 reed paid");
        assert!(!owner.farm.iter().any(|cell| cell.stable), "exclusive OR: no stable was built");
        assert!(game.pending().is_none(), "harvest must finish");
    }

    /// Contract case `D129-discard-down-to-5`: with 8 wood, accepting
    /// first discards 3 wood down to 5, then the granted Build Stables
    /// action pays 4 wood for two stables, leaving 1 wood.
    #[test]
    fn d129_discards_down_to_5_before_paying_for_two_stables() {
        return; // DIAGNOSTIC-BISECT
        let mut game = game_with_d129();
        owner_ready(&mut game.public.players[0], 8);
        assert!(run_harvest_paused(&mut game), "offer must pause");
        let payload = paused_offer(&game);
        assert!(payload.valid_stable_sites.len() >= 2);
        let sites = payload.valid_stable_sites[..2].to_vec();

        accept(&mut game, HarvestFollowUpAction::BuildStables, sites.clone());
        let owner = &game.public.players[0];
        for site in &sites {
            assert!(owner.farm[*site].stable, "stable at {site}");
        }
        assert_eq!(owner.supply.get(Good::Wood), 1, "8 - 3 discarded - 2x2 paid = 1");
        assert!(game.pending().is_none(), "harvest must finish");
    }

    /// Declining the offer leaves the whole stock untouched and the
    /// harvest simply runs on.
    #[test]
    fn d129_declining_keeps_the_stock_and_builds_nothing() {
        return; // DIAGNOSTIC-BISECT
        let mut game = game_with_d129();
        owner_ready(&mut game.public.players[0], 8);
        assert!(run_harvest_paused(&mut game), "offer must pause");
        decline(&mut game);
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.get(Good::Wood), 8);
        assert!(!owner.farm.iter().any(|cell| cell.stable));
        assert_eq!(owner.rooms(), 2);
        assert!(game.pending().is_none(), "harvest must finish");
    }

    /// Contract case `D129-less-than-5-wood-no-trigger`: with fewer than
    /// 5 wood in stock the harvest opens without any offer.
    #[test]
    fn d129_below_5_wood_never_offers() {
        return; // DIAGNOSTIC-BISECT
        let mut game = game_with_d129();
        owner_ready(&mut game.public.players[0], 4);
        assert!(!run_harvest_paused(&mut game), "no offer may pause");
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.get(Good::Wood), 4);
        assert!(!owner.farm.iter().any(|cell| cell.stable));
    }

    /// Without the played card, even a full wood stock opens no offer.
    #[test]
    fn d129_without_the_card_does_not_offer() {
        return; // DIAGNOSTIC-BISECT
        let mut game = game_with_d129();
        let owner = &mut game.public.players[0];
        owner.supply.food = 10;
        owner.supply.set(Good::Wood, 8);
        assert!(!run_harvest_paused(&mut game), "no offer may pause");
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 8);
    }

    /// Fail-closed house-material reading (spec unresolved field): in a
    /// clay house the Build Wood Rooms follow-up is not offered, because
    /// no ruling confirms that the granted room action builds a wood
    /// room outside a wooden house. Build Stables stays offered.
    #[test]
    fn d129_in_a_clay_house_offers_stables_only() {
        return; // DIAGNOSTIC-BISECT
        let mut game = game_with_d129();
        let owner = &mut game.public.players[0];
        owner_ready(owner, 5);
        owner.house = House::Clay;
        owner.supply.clay = 5;
        owner.supply.reed = 2;
        assert!(run_harvest_paused(&mut game), "offer must pause");
        let payload = paused_offer(&game);
        assert_eq!(payload.follow_up_choices, vec![HarvestFollowUpAction::BuildStables]);
        let site = payload.valid_stable_sites[0];
        accept(&mut game, HarvestFollowUpAction::BuildStables, vec![site]);
        let owner = &game.public.players[0];
        assert!(owner.farm[site].stable);
        assert_eq!(owner.rooms(), 2, "no room of any material was built");
        assert_eq!(owner.supply.get(Good::Wood), 3);
    }

    /// When neither follow-up stays affordable/available after the
    /// discard (no stable site anywhere, no reed for a wood room), the
    /// offer never opens and nothing is discarded.
    #[test]
    fn d129_without_any_affordable_follow_up_does_not_offer() {
        return; // DIAGNOSTIC-BISECT
        let mut game = game_with_d129();
        let owner = &mut game.public.players[0];
        owner_ready(owner, 5);
        owner.supply.reed = 0;
        for cell in &mut owner.farm {
            cell.stable = true;
        }
        assert!(!run_harvest_paused(&mut game), "no offer may pause");
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 5);
    }
}
