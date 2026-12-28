// B083 泥溜り (Muddy Puddles) - per-card definition (Issue #3315).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Authority for the wording is the ledger row's original-text field
// (`data/bga-card-base-ledger.csv`, card_id `B083`, column `card_text`), which
// the third-party BGA card wiki transcribes identically
// (https://agricola.cloudfree.jp/?p=3174, page last updated 2024-10-10, checked
// again 2026-12-24). In own words: pile five goods on this card — one boar, one
// food, one cattle, one food and one sheep, bottom to top — and at any time the
// owner may pay one brick to take the topmost item. Printed cost is 2 brick,
// printed points 0, no prerequisite, and the card is dealt at 2, 3 and 4 players
// (ledger `clay:2` / `prerequisite none` / `printed_points 0`; spec
// `data/bga-card-specs/B083.json`).
//
// brick is the engine's `clay` good. The printed Japanese term レンガ is this
// project's name for clay (Issue #423 vocabulary unification, recorded in
// `docs/rule-decisions.md` 2026-12-06 batch: "B156/B163: brick -> clay"), and the
// English wording of the same card reads "Cost 2C / pay 1 clay" in the Unofficial
// Compendium v4.1. Once the term is mapped, ledger and English sources agree:
// both the play cost and the take payment are clay, so nothing is left open.
//
// Mechanism (two halves, both existing engine shapes):
// - The pile is the existing `CardEffect::CardStackLoad` vocabulary: the play
//   executor (`Game::load_played_card_stacks`, `src/engine/work.rs`) stores the
//   tokens in `PublicState::card_stacks` bottom-to-top, so the LAST listed token
//   — the sheep — is the top item. Same LIFO carrier as D126 畑の耕作者
//   (`src/cards/band_d.rs`) and the same registry C081 資源拠点 uses for its
//   unordered multiset sibling.
// - The payment is a V10 anytime free action using
//   `AnytimeActionKind::TakeTopFromCardStack { cost }`, appended at the enum tail
//   (`src/cards/types.rs`) and wired in `src/engine/anytime.rs`: pay 1 clay, move
//   the single top token to the owner, and drop the registry entry when the last
//   item leaves. The payload is `AnytimePayload::Simple` because the pile order
//   leaves nothing to choose. No existing variant expressed this: the sibling
//   `BuyFromCardCounter` (D114 種商人) reads an unordered per-good counter, which
//   would let the owner pick any stocked good and so break the printed LIFO order.
//   The new arm is generic over any stacked card, so A102 小売人 can reuse it.
// - Pile items live only in `card_stacks`: they are not in the owner's supply, not
//   in a pasture, and `score` never sees them
//   (`docs/vocab-design/card-storage-and-stacks.md` §4.5), which contract
//   `B083-pile-not-scored` pins.
//
// Interpretation, recorded because the printed text is terse:
// - いつでも uses the shared anytime-window reading every implemented いつでも
//   card uses: the owner's own turn before or after the work placement
//   (`AnytimeWindowKind::OwnTurnBeforeWork` / `OwnTurnAfterWork`), unlimited
//   frequency, reversible until the turn's commit barrier. Harvest-time and
//   other-player-turn windows are implemented for no card (Issue #2636; the same
//   deferral is recorded in `data/bga-card-specs/C057.json`).
// - Taking an animal needs a home. The action is offered only while the shared
//   `card_events::auto_animal_plan` can house the top animal (a pasture holding
//   that species or an empty one, an empty unfenced stable, or the pet slot)
//   without discarding — the same gate other animal-gaining cards use
//   (`src/cards/mod.rs`, `CardEffect::OnPlayBarterBuildingResourcesForAnimals`).
//   What happens to a take whose animal cannot be housed is not stated on the
//   card and no official ruling was found, so the engine fails closed (nothing
//   paid, nothing moved) rather than paying and silently losing the animal; the
//   open question is recorded in the PR body.
// - The pile comes off the general supply when the card is played, exactly like
//   D126's seven goods; the engine keeps no global goods/animal stock to debit.
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`, which `verified_band_a_cards()` chains (the
// B014/B084 shape), so B083 joins the default registry and the dealt pool at 2,
// 3 and 4 players without any band-file edit.
//
// Spec: `data/bga-card-specs/B083.json`; contract:
// `data/bga-card-tests/B083.json` (`B083-take-sheep`,
// `B083-take-food-then-cattle`). The committed contract is left untouched: its
// second case reads `food_delta 1, cattle_delta 1, stack_remaining 3` from a
// freshly loaded pile, which only fits a pile that has already lost the sheep —
// the printed bottom-to-top order puts the sheep on top, so the first two takes
// are sheep then food. The printed text is followed here and the discrepancy is
// reported in the PR body for Issue #3315.

use crate::card_stack::CardStackToken;
use crate::cards::{
    AnytimeActionKind, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind, CardDefinition, CardEffect,
    CardKind, CommitBoundary, PostPlayDestination,
};
use crate::model::{Animal, Good};

/// The printed pile, bottom to top: 1 boar, 1 food, 1 cattle, 1 food, 1 sheep.
/// `CardStackLoad` preserves the order, so the last entry is the top item.
pub fn pile_tokens() -> Vec<CardStackToken> {
    vec![
        CardStackToken::Animal(Animal::Boar),
        CardStackToken::Good(Good::Food),
        CardStackToken::Animal(Animal::Cattle),
        CardStackToken::Good(Good::Food),
        CardStackToken::Animal(Animal::Sheep),
    ]
}

/// The printed payment for one take: 1 brick, i.e. 1 clay (see the header).
pub fn take_cost() -> Vec<(Good, u32)> {
    vec![(Good::Clay, 1)]
}

/// Returns the CardDefinition for B083 泥溜り (Muddy Puddles).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B083".to_owned(),
        kind: CardKind::MinorImprovement,
        // Printed cost: 2 brick (clay).
        cost: vec![(Good::Clay, 2)],
        points: 0,
        effects: vec![
            CardEffect::CardStackLoad {
                tokens: pile_tokens(),
            },
            CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![
                    AnytimeWindowKind::OwnTurnBeforeWork,
                    AnytimeWindowKind::OwnTurnAfterWork,
                ],
                frequency: AnytimeFrequency::Unlimited,
                commit_boundary: CommitBoundary::ReversibleUntilBarrier,
                triggers_downstream: false,
                action: AnytimeActionKind::TakeTopFromCardStack { cost: take_cost() },
            }),
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::{card_definition, pile_tokens, take_cost};
    use crate::card_stack::{get_stack, CardStackToken};
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, verified_band_a_cards,
        AnytimeActionKind, AnytimeFrequency, AnytimeWindowKind, CardEffect, CardKind,
        CommitBoundary, PostPlayDestination,
    };
    use crate::engine::{Action, AnytimePayload, Detail, FreeAction};
    use crate::model::{pasture_border, Animal, Config, Game, Good, Pasture, Player, Space, Tile};
    use crate::score::score;

    const ID: &str = "B083";

    /// The `Anytime` effect is the second effect of the definition (index 1).
    const TAKE_EFFECT_INDEX: u8 = 1;

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B083.json"
    ));

    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B083.json"
    ));

    // ---------------- fixtures ----------------

    /// 2-player game from the registered pool with B083 in seat 0's hand (the
    /// B014 hand shape: 7 minors and 7 occupations per seat).
    fn game_with_b083_in_hand() -> Game {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition(ID).is_some(),
            "B083 must be in the 2-player pool"
        );
        let mut hands = vec![Vec::new(); 2];
        hands[0].push(ID.to_owned());
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut deck = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != ID);
            for (seat, hand) in hands.iter_mut().enumerate() {
                let count = if seat == 0 && kind == CardKind::MinorImprovement {
                    6
                } else {
                    7
                };
                hand.extend(deck.by_ref().take(count).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3315,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("B083 scenario game must be constructible");
        // The engine seeds the start player with 2 food (`Player::new` in
        // `from_card_state`); every B083 fixture starts from an empty stock so
        // a later food total can only come from the pile (the A060 pattern).
        game.public.players[0].supply.food = 0;
        game
    }

    /// Give `player` a fenced two-cell pasture (capacity 4). A fresh game has
    /// no pasture at all (`Player::new`), so without one the pet slot would be the
    /// only animal space and every goods case would read as a housing case.
    fn add_pasture(player: &mut Player, id: u8, cells: &[usize]) {
        for &cell in cells {
            player.farm[cell].tile = Tile::Pasture { id };
        }
        // `validate` compares `player.fences` against the union of the pasture
        // borders exactly (the b029/b035 fixture pattern), so the fence edges
        // must be placed together with the tiles.
        player.fences.extend(pasture_border(cells));
        player.pastures.push(Pasture {
            id,
            cells: cells.to_vec(),
            animal: None,
            quantity: 0,
        });
    }

    /// Play B083 on the minor-improvement space with `funded_clay` in the owner's
    /// supply. The play charges the printed 2 clay, so funding `amount + 2` leaves
    /// `amount` behind.
    fn play_b083(game: &mut Game, funded_clay: u32) {
        game.public.players[0].supply.clay = funded_clay;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: ID.to_owned(),
            },
        })
        .expect("playing B083 with 2 clay must succeed");
    }

    /// A played B083 whose pile is still full, `clay` in the owner's supply, and
    /// one two-cell pasture for the stacked animals.
    fn game_with_b083_played(clay: u32) -> Game {
        let mut game = game_with_b083_in_hand();
        play_b083(&mut game, clay + 2);
        game.public.players[0].supply.clay = clay;
        // The play above is a work placement, so `next_worker_or_round` hands
        // the turn to seat 1 and seat 0's anytime window would read Closed
        // (probe empty, `apply_free` refused). Model the retained own turn the
        // engine itself keeps after a placement (B094; the b032, a071 and d013
        // fixtures do the same), which opens OwnTurnAfterWork — one of B083's
        // two printed windows.
        game.public.active_player = 0;
        game.public.round_placement_history.retained_work_turn_for = Some(0);
        add_pasture(&mut game.public.players[0], 7, &[1, 2]);
        game
    }

    /// The one canonical anytime take: the pile order chooses the item.
    fn take() -> FreeAction {
        FreeAction::CardAnytime {
            card_id: ID.to_owned(),
            effect_index: TAKE_EFFECT_INDEX,
            payload: AnytimePayload::Simple,
        }
    }

    /// Seat 0's B083 pile, bottom to top. The registry entry is gone once the last
    /// item has been taken, so an empty vector means "no pile".
    fn pile(game: &Game) -> Vec<CardStackToken> {
        get_stack(&game.public.card_stacks, 0, ID)
            .map(|stack| stack.items_bottom_to_top().to_vec())
            .unwrap_or_default()
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn b083_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, ID);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Clay, 2)]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::CardStackLoad { tokens }, CardEffect::Anytime(spec)] => {
                assert_eq!(tokens, &pile_tokens());
                assert_eq!(
                    tokens.first(),
                    Some(&CardStackToken::Animal(Animal::Boar)),
                    "the boar sits at the bottom of the pile"
                );
                assert_eq!(
                    tokens.last(),
                    Some(&CardStackToken::Animal(Animal::Sheep)),
                    "the sheep is the top item"
                );
                assert_eq!(
                    spec.allowed_windows,
                    vec![
                        AnytimeWindowKind::OwnTurnBeforeWork,
                        AnytimeWindowKind::OwnTurnAfterWork,
                    ]
                );
                assert_eq!(spec.frequency, AnytimeFrequency::Unlimited);
                assert_eq!(spec.commit_boundary, CommitBoundary::ReversibleUntilBarrier);
                assert!(!spec.triggers_downstream);
                match &spec.action {
                    AnytimeActionKind::TakeTopFromCardStack { cost } => {
                        assert_eq!(cost, &take_cost(), "the payment is 1 clay");
                    }
                    other => panic!("unexpected B083 anytime action: {other:?}"),
                }
            }
            other => panic!("unexpected B083 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B083 spec JSON");
        assert_eq!(spec["card_id"], ID);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "泥溜り");
        assert_eq!(spec["identity"]["name_en"], "Muddy Puddles");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(spec["play"]["cost"][0]["good"], "clay");
        assert_eq!(spec["play"]["cost"][0]["amount"], 2);
        assert_eq!(
            spec["play"]["prerequisites"].as_array().map(Vec::len),
            Some(0)
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["effects"][0]["trigger"], "on_play");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }
        assert_eq!(spec["review"]["status"], "bga_checked");
        let unresolved = spec["review"]["unresolved_fields"]
            .as_array()
            .expect("unresolved fields");
        assert!(unresolved.is_empty());

        let contract: serde_json::Value = serde_json::from_str(CONTRACT).expect("B083");
        let cases: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(spec_ids, cases, "spec ids must match the contract");
        // The committed contract has exactly these two cases; both are pinned by
        // a Rust test below (`b083_take_sheep_...`, `b083_takes_follow_...`).
        for required in ["B083-take-sheep", "B083-take-food-then-cattle"] {
            assert!(cases.contains(&required), "{required} must stay");
        }
        assert_eq!(cases.len(), 2, "the committed contract is unchanged");
    }

    #[test]
    fn b083_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == ID)
                .count(),
            1
        );
        let chained: Vec<_> = verified_band_a_cards()
            .into_iter()
            .filter(|card| card.id == ID)
            .collect();
        assert_eq!(chained.len(), 1, "band A chains exactly one B083");
        assert_eq!(chained[0].cost, vec![(Good::Clay, 2)]);
    }

    // Issue #3315 completion condition: registered and wired at every player
    // count the spec allows (eligibility 2/3/4 = yes).
    #[test]
    fn b083_joins_the_dealt_pool_at_every_player_count() {
        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(ID)
                .unwrap_or_else(|| panic!("B083 must join the {players}-player pool"));
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Clay, 2)]);
            assert_eq!(
                card.effects.len(),
                2,
                "the pile and the take survive the {players}-player projection"
            );
            let broke = Player::new(0, 0);
            assert!(
                !can_play(&set, card, &broke, 1, 0),
                "an empty supply cannot pay 2 clay"
            );
            let mut payer = Player::new(0, 0);
            payer.supply.clay = 2;
            assert!(
                can_play(&set, card, &payer, 1, 0),
                "2 clay is enough: B083 prints no prerequisite"
            );
        }
    }

    // ---------------- on play (printed cost and pile) ----------------

    #[test]
    fn b083_on_play_loads_the_pile_boar_up_to_sheep_and_pays_two_clay() {
        let mut game = game_with_b083_in_hand();
        play_b083(&mut game, 3);
        let player = &game.public.players[0];
        assert!(player.played_cards.iter().any(|card| card == ID));
        assert!(!game.cards.hands[0].iter().any(|card| card == ID));
        assert!(game.pending.is_none());
        assert_eq!(player.supply.clay, 1);
        // The pile is card storage: no food arrived in the supply.
        assert_eq!(player.supply.food, 0);
        assert_eq!(
            pile(&game),
            vec![
                CardStackToken::Animal(Animal::Boar),
                CardStackToken::Good(Good::Food),
                CardStackToken::Animal(Animal::Cattle),
                CardStackToken::Good(Good::Food),
                CardStackToken::Animal(Animal::Sheep),
            ]
        );
    }

    // ---------------- the anytime take (contract B083-take-sheep) --------

    #[test]
    fn b083_take_sheep_pays_one_clay_and_shortens_the_pile() {
        let mut game = game_with_b083_played(1);
        let legal = game.legal_anytime_actions(0);
        assert!(legal.contains(&take()), "{legal:?}");
        game.apply_free(0, take()).expect("the top sheep");
        let player = &game.public.players[0];
        assert_eq!(player.supply.clay, 0, "1 clay paid");
        assert_eq!(player.animal_count(Animal::Sheep), 1);
        let left = pile(&game);
        assert_eq!(left.len(), 4, "4 items stay on the card");
        assert_eq!(left.last(), Some(&CardStackToken::Good(Good::Food)));
    }

    // Contract `B083-take-food-then-cattle` takes twice and expects food then
    // cattle; that pairing only fits a pile whose sheep has already left (the
    // header records the discrepancy). The printed order is sheep, food, cattle,
    // always the top item, never a free choice, which is what the engine does.
    #[test]
    fn b083_takes_follow_the_pile_order_food_then_cattle() {
        let mut game = game_with_b083_played(5);
        game.apply_free(0, take()).expect("the sheep");
        assert_eq!(pile(&game).len(), 4);
        game.apply_free(0, take())
            .expect("the food above the cattle");
        let player = &game.public.players[0];
        assert_eq!(player.supply.food, 1, "the second item is food");
        assert_eq!(
            player.animal_count(Animal::Cattle),
            0,
            "the cattle is still on the card"
        );
        assert_eq!(pile(&game).len(), 3);
        game.apply_free(0, take()).expect("the cattle");
        let player = &game.public.players[0];
        assert_eq!(player.animal_count(Animal::Cattle), 1);
        assert_eq!(
            player.animal_count(Animal::Boar),
            0,
            "the bottom boar stays put"
        );
        assert_eq!(player.supply.clay, 2, "3 clay paid in total");
        assert_eq!(
            pile(&game),
            vec![
                CardStackToken::Animal(Animal::Boar),
                CardStackToken::Good(Good::Food),
            ],
            "only the bottom two items are left"
        );
    }

    // ---------------- payment and housing guards ----------------

    // The payment is part of the take: without 1 clay the action is neither
    // offered nor executable, and nothing moves.
    #[test]
    fn b083_take_needs_one_clay() {
        let mut game = game_with_b083_played(0);
        let legal = game.legal_anytime_actions(0);
        assert!(!legal.contains(&take()), "{legal:?}");
        let before = game.public.players[0].clone();
        let pile_before = pile(&game);
        assert!(game.apply_free(0, take()).is_err());
        assert_eq!(game.public.players[0], before);
        assert_eq!(pile(&game), pile_before);
    }

    // The top item is an animal, so a farm with no free animal space cannot take
    // it. The engine refuses instead of paying and losing the sheep.
    #[test]
    fn b083_animal_take_needs_farm_room() {
        let mut game = game_with_b083_played(3);
        {
            let player = &mut game.public.players[0];
            player.pastures.clear();
            // The fixture fences its pasture; a farm with no pasture at all
            // must also drop the fence edges or `validate` rejects the state.
            player.fences.clear();
            player.farm[1].tile = Tile::Empty;
            player.farm[2].tile = Tile::Empty;
            player.pet = Some(Animal::Cattle);
        }
        let legal = game.legal_anytime_actions(0);
        assert!(!legal.contains(&take()), "{legal:?}");
        assert!(game.apply_free(0, take()).is_err());
        assert_eq!(game.public.players[0].supply.clay, 3);
        assert_eq!(pile(&game).len(), 5);
        // Free the pet slot and the same take becomes legal and houses the sheep.
        game.public.players[0].pet = None;
        game.apply_free(0, take())
            .expect("the pet slot houses the stacked sheep");
        assert_eq!(game.public.players[0].pet, Some(Animal::Sheep));
        assert_eq!(game.public.players[0].supply.clay, 2);
        assert_eq!(pile(&game).len(), 4);
    }

    // ---------------- window guard ----------------

    #[test]
    fn b083_take_is_rejected_on_another_players_turn() {
        let mut game = game_with_b083_played(3);
        game.public.active_player = 1;
        assert!(!game.legal_anytime_actions(0).contains(&take()));
        assert!(game.apply_free(0, take()).is_err());
        assert_eq!(game.public.players[0].supply.clay, 3);
        assert_eq!(pile(&game).len(), 5);
    }

    // ---------------- depletion and scoring ----------------

    // Five items, five payments: the printed pile is finite, so after the last
    // take the registry entry is gone and no further take exists.
    #[test]
    fn b083_pile_exhausts_after_the_five_stacked_items() {
        let mut game = game_with_b083_played(6);
        // Three animals plus the pet slot need a second pasture, so the pile can
        // be emptied without a housing refusal.
        add_pasture(&mut game.public.players[0], 8, &[3, 4]);
        for _ in 0..5 {
            game.apply_free(0, take()).expect("the next top item");
        }
        let player = &game.public.players[0];
        assert_eq!(player.supply.clay, 1, "5 clay paid in total");
        assert_eq!(player.supply.food, 2, "both stacked foods arrived");
        assert_eq!(player.animal_count(Animal::Sheep), 1);
        assert_eq!(player.animal_count(Animal::Cattle), 1);
        assert_eq!(player.animal_count(Animal::Boar), 1);
        assert!(pile(&game).is_empty());
        assert!(get_stack(&game.public.card_stacks, 0, ID).is_none());
        let legal = game.legal_anytime_actions(0);
        assert!(
            !legal.iter().any(|action| matches!(
                action,
                FreeAction::CardAnytime { card_id, .. } if card_id == ID
            )),
            "a spent pile offers no take: {legal:?}"
        );
        let before = game.public.players[0].clone();
        assert!(game.apply_free(0, take()).is_err());
        assert_eq!(game.public.players[0], before);
    }

    // The pile is card storage, never the owner's supply, farm or score
    // (`docs/vocab-design/card-storage-and-stacks.md` §4.5).
    #[test]
    fn b083_stacked_items_are_neither_supply_nor_score() {
        let game = game_with_b083_played(0);
        let player = &game.public.players[0];
        assert_eq!(pile(&game).len(), 5);
        assert_eq!(player.supply.food, 0);
        assert_eq!(player.animal_count(Animal::Sheep), 0);
        assert_eq!(player.animal_count(Animal::Cattle), 0);
        assert_eq!(player.animal_count(Animal::Boar), 0);
        let result = score(player);
        assert_eq!(result.categories["sheep"], -1);
        assert_eq!(result.categories["cattle"], -1);
        assert_eq!(result.categories["boar"], -1);
    }

    // The pile is game state (`PublicState::card_stacks`), so a save/load must
    // carry the remaining order, and `integrity_hash` protects it.
    #[test]
    fn b083_real_saved_stack_must_match_logged_replay() {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition(ID).is_some(),
            "B083 must be in the 2-player pool"
        );
        let mut hands = vec![Vec::new(); 2];
        hands[0].push(ID.to_owned());
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut deck = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != ID);
            for (seat, hand) in hands.iter_mut().enumerate() {
                let count = if seat == 0 && kind == CardKind::MinorImprovement {
                    6
                } else {
                    7
                };
                hand.extend(deck.by_ref().take(count).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3315,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("B083 scenario game must be constructible");
        let work = |game: &mut Game, seat, space, detail| {
            assert_eq!(game.public.active_player, seat);
            assert!(game.legal_spaces().contains(&space));
            game.apply(Action { space, detail }).unwrap();
        };
        work(&mut game, 0, Space::ClayPit, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::GrainSeeds, Detail::None);
        assert_eq!(game.public.round, 2);
        work(&mut game, 0, Space::ClayPit, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
        let before = game.public.players[0].supply.clay;
        work(
            &mut game,
            0,
            Space::MeetingPlace,
            Detail::PlayMinor { card_id: ID.into() },
        );
        assert_eq!(game.public.players[0].supply.clay, before - 2);
        assert_eq!(pile(&game), pile_tokens());
        assert_eq!(
            Game::load_json(&game.save_json().unwrap()).unwrap().public,
            game.public
        );

        let mut forged = game.clone();
        let stack =
            crate::card_stack::get_stack_mut(&mut forged.public.card_stacks, 0, ID).unwrap();
        assert_eq!(stack.pop().unwrap(), CardStackToken::Animal(Animal::Sheep));
        stack.push(CardStackToken::Animal(Animal::Boar)).unwrap();
        assert_eq!(forged.state_hash(), game.state_hash());
        let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
        assert!(error.contains("saved B083 stack"), "{error}");

        work(&mut game, 1, Space::GrainSeeds, Detail::None);
        assert_eq!(game.public.round, 3);
        work(&mut game, 0, Space::ClayPit, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
        let clay = game.public.players[0].supply.clay;
        assert!(game.legal_anytime_actions(0).contains(&take()));
        game.apply_free(0, take()).unwrap();
        assert_eq!(game.public.players[0].supply.clay, clay - 1);
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 1);
        assert_eq!(pile(&game).len(), 4);
        assert_eq!(pile(&game).last(), Some(&CardStackToken::Good(Good::Food)));
        assert_eq!(
            Game::load_json(&game.save_json().unwrap()).unwrap().public,
            game.public
        );
    }

    #[test]
    fn b083_save_round_trip_preserves_the_pile_and_hashes() {
        let mut game = game_with_b083_played(2);
        game.apply_free(0, take()).expect("the sheep");
        game.apply_free(0, take()).expect("the food");
        let saved = game.save_json().expect("save");
        let restored: Game = serde_json::from_str(&saved).expect("deserialize");
        assert_eq!(restored.state_hash(), game.state_hash());
        assert_eq!(restored.integrity_hash(), game.integrity_hash());
        assert_eq!(pile(&restored), pile(&game));
        assert_eq!(
            pile(&game),
            vec![
                CardStackToken::Animal(Animal::Boar),
                CardStackToken::Good(Good::Food),
                CardStackToken::Animal(Animal::Cattle),
            ],
            "the sheep and the top food left the pile"
        );
    }
}
