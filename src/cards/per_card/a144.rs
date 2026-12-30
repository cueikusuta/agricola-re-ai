// A144 係争物取り扱い人 (Sequestrator) - per-card definition (Issue #818).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (source of truth: data/bga-card-base-ledger.csv row A144
// `card_text`): 「このカードの上に葦3とレンガ4を置く。次に牧場3/畑タイル5を
// 達成したプレイヤーはカードに置いた葦3/レンガ4を得る。（さかのぼって適用
// しない）」 ("Place 3 reed and 4 clay on this card. The next player to reach
// 3 pastures / 5 field tiles gains the 3 reed / 4 clay placed on the card.
// (Not retroactive.)")
//
// Sources: the ledger row (card_text, cost `none`, prerequisite `none`,
// 0 printed points, eligible 3/4 players only) and
// data/bga-card-specs/A144.json (`bga_checked`, no unresolved fields).
// The eligibility basis recorded in the ledger is the Consul Dirigens
// rules (official Asmodee PDF, `eligibility_source_url` column); the
// card-text reference pages (agricola.cloudfree.jp ?p=3281 and the English
// list page) are third-party wiki pages (secondary, non-official). No
// official ruling contradicts the printed text on the points below, and
// no non-official source is used to override it:
// - 「達成したプレイヤー」 has no owner exclusion, so the owner may also
//   claim by crossing a threshold after playing the card. The project
//   vocabulary notes describe A144 the same way (達成者は他者含む,
//   docs/vocab-design/card-storage-and-stacks.md).
// - 「畑タイル」 counts physical field tiles on the 15-cell farmyard
//   (`Player::farm_fields`); virtual card fields are not tiles. The spec
//   parameter name `field_tiles_at_least` says the same.
// - 「さかのぼって適用しない」 is a transition condition: only a
//   `< threshold -> >= threshold` crossing after the snapshot settles.
//   See `src/a144_milestone.rs` for the settlement design and hook points.
//
// Identity (ledger row + spec): occupation, no play cost, no printed
// prerequisite, 0 printed points, `post_play = played_area`. NOT printed
// at 2 players (ledger/spec `eligible_2: no`, `eligible_3/4: yes`;
// Consul Dirigens eligibility), declared as the leading
// `Prerequisite { MinimumPlayers(3) }` exactly like D133 — the deal pool
// takes player-count eligibility from the ledger columns, and the
// prerequisite records the same rule on the definition itself.
//
// Effect: the deposit itself rides the existing
// `CardEffect::OnPlayPlaceOnCard` vocabulary (one effect per good, from
// the general supply onto the card), so no new effect variant is needed.
// The milestone payout is NOT a per-owner trigger: any seat may claim,
// so it cannot ride the owner-scoped dispatcher scans. Instead
// `crate::a144_milestone::settle` runs at the exits of the farm-changing
// entry points (work action funnel, pending-resume funnel, round start)
// and pays the pool to the seat whose counts crossed. The spec JSON
// encodes this as a single `place_rewards_on_card` step with two
// milestone rewards; the Rust encoding splits the deposit into the two
// `OnPlayPlaceOnCard` effects and keeps the thresholds in
// `a144_milestone` (the same numbers as the spec parameters).
//
// Spec: data/bga-card-specs/A144.json (`review.status = bga_checked`,
// test cases `A144-normal`, `A144-claim`, `A144-not-retroactive`),
// contract: data/bga-card-tests/A144.json. The spec and ledger both
// record `implementation_status: tested` after this card lands
// (`scripts/validate_bga_card_specs.py`).
//
// Registered through build.rs's per-card collector: `verified_band_a_cards`
// appends `all_per_card_definitions()`, so A144 joins the default registry
// and the 3-/4-player deal pools without editing any band file.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for A144 係争物取り扱い人 (Sequestrator).
///
/// Occupation, no cost, 0 printed points; the leading `MinimumPlayers(3)`
/// prerequisite records the ledger's 2-player ineligibility. Playing the
/// card places 3 reed and 4 clay from the general supply onto it; the
/// milestone payout is settled by `crate::a144_milestone::settle` — see
/// the file header for the printed text and the claim reading.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A144".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            },
            CardEffect::OnPlayPlaceOnCard {
                good: Good::Reed,
                amount: 3,
            },
            CardEffect::OnPlayPlaceOnCard {
                good: Good::Clay,
                amount: 4,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::a144_milestone::{settle, snapshot};
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, default_registry, CardDefinition, CardEffect,
        CardKind, CardRequirement, CardSet, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Pasture, Space, Tile};

    const ID: &str = "A144";
    const LEDGER: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-base-ledger.csv"
    ));
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A144.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A144.json"
    ));

    // ---------------- definition / ledger / spec / registration ----------------

    #[test]
    fn a144_definition_matches_the_printed_card_and_ledger() {
        let definition = card_definition();
        assert_eq!(definition.id, ID);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![], "the occupation is free to play");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::OnPlayPlaceOnCard {
                    good: Good::Reed,
                    amount: 3,
                },
                CardEffect::OnPlayPlaceOnCard {
                    good: Good::Clay,
                    amount: 4,
                },
            ],
            "deposit = 3 reed + 4 clay from the general supply onto the card"
        );
        // The settlement thresholds are the printed milestones themselves.
        assert_eq!(crate::a144_milestone::PASTURE_THRESHOLD, 3);
        assert_eq!(crate::a144_milestone::FIELD_TILE_THRESHOLD, 5);

        // Cross-check the authoritative ledger row (`A144`).
        let ledger_row = LEDGER
            .lines()
            .find(|line| line.starts_with("A144,"))
            .expect("A144 row must exist in data/bga-card-base-ledger.csv");
        let cols: Vec<&str> = ledger_row.split(',').collect();
        assert_eq!(cols.len(), 35, "ledger columns for A144: {ledger_row}");
        assert_eq!(cols[33], "passed", "web_test_status");
        assert_eq!(cols[34], "passed", "simulator_test_status");
        assert_eq!(cols[0], "A144");
        assert_eq!(cols[1], "A");
        assert_eq!(cols[2], "occupation");
        assert_eq!(cols[3], "係争物取り扱い人");
        assert_eq!(cols[4], "Sequestrator");
        assert_eq!(cols[6], "none");
        assert_eq!(cols[8], "none");
        assert_eq!(cols[9], "0");
        assert_eq!(cols[20], "no", "eligible_2");
        assert_eq!(cols[21], "yes", "eligible_3");
        assert_eq!(cols[22], "yes", "eligible_4");
        assert_eq!(cols[27], "tested", "implementation_status");
        assert!(cols[32].contains("葦3とレンガ4"), "card_text: {}", cols[32]);
        assert!(cols[32].contains("牧場3"), "card_text: {}", cols[32]);
        assert!(cols[32].contains("畑タイル5"), "card_text: {}", cols[32]);
        assert!(cols[32].contains("さかのぼって適用しない"), "card_text: {}", cols[32]);

        // Cross-check the spec and contract metadata. The spec encodes the
        // deposit as one `place_rewards_on_card` step whose rewards carry
        // the two milestone thresholds; the Rust encoding splits the
        // deposit into two `OnPlayPlaceOnCard` effects (see file header).
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A144 spec JSON");
        assert_eq!(spec["card_id"], ID);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "係争物取り扱い人");
        assert_eq!(spec["identity"]["name_en"], "Sequestrator");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["bga"]["eligibility"]["2"], "no");
        assert_eq!(spec["bga"]["eligibility"]["3"], "yes");
        assert_eq!(spec["bga"]["eligibility"]["4"], "yes");
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        let rewards = &spec["effects"][0]["steps"][0]["params"]["rewards"];
        assert_eq!(rewards[0]["trigger"], "pastures_at_least");
        assert_eq!(rewards[0]["n"], 3);
        assert_eq!(rewards[0]["good"], "reed");
        assert_eq!(rewards[0]["amount"], 3);
        assert_eq!(rewards[1]["trigger"], "field_tiles_at_least");
        assert_eq!(rewards[1]["n"], 5);
        assert_eq!(rewards[1]["good"], "clay");
        assert_eq!(rewards[1]["amount"], 4);

        let tests: serde_json::Value = serde_json::from_str(CONTRACT).expect("A144 contract JSON");
        let contract_ids: Vec<&str> = tests["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec test_case_ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(contract_ids, spec_ids, "spec ids must match the contract");
        assert_eq!(
            contract_ids,
            vec!["A144-normal", "A144-claim", "A144-not-retroactive"],
            "all three printed contract cases must stay"
        );
    }

    #[test]
    fn a144_is_collected_exactly_once_and_dealt_at_three_and_four_players() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains:
        // exactly one A144 reaches the default registry and the 3-/4-player
        // deal pools, while the printed 2-player ineligibility keeps it out
        // of the 2-player pool.
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == ID)
                .count(),
            1
        );
        assert_eq!(
            all_per_card_definitions()
                .into_iter()
                .find(|card| card.id == ID)
                .expect("A144 in the per-card collector"),
            card_definition()
        );
        let registry = default_registry();
        let entry = registry
            .get_by_external(ID)
            .expect("A144 in default registry");
        use crate::card_pool::Eligibility;
        assert_eq!(entry.review.eligible_at_2, Eligibility::No);
        assert_eq!(entry.review.eligible_at_3, Eligibility::Yes);
        assert_eq!(entry.review.eligible_at_4, Eligibility::Yes);
        assert_eq!(
            entry.to_card_definition(),
            card_definition(),
            "the registry keeps the printed definition"
        );
        assert!(card_set_for_game(3, true).definition(ID).is_some());
        assert!(card_set_for_game(4, true).definition(ID).is_some());
        assert!(card_set_for_game(2, true).definition(ID).is_none());
    }

    // ---------------- fixtures ----------------

    /// Pool remaining on the card in `owner`'s played area: (reed, clay).
    fn pool_of(game: &Game, owner: usize) -> (u32, u32) {
        let goods = game
            .public
            .card_accumulations
            .get(&owner)
            .and_then(|cards| cards.get(ID));
        let reed = goods
            .and_then(|goods| goods.get(&Good::Reed))
            .copied()
            .unwrap_or(0);
        let clay = goods
            .and_then(|goods| goods.get(&Good::Clay))
            .copied()
            .unwrap_or(0);
        (reed, clay)
    }

    /// Build a 3-player game where seat 0 holds A144 plus a full
    /// 7-occupation / 7-minor hand and starts first. The set is padded with
    /// inert cards (the D155 fixture pattern) so no filler card's triggers
    /// can open a pending decision mid-game; default-pool registration is
    /// covered separately by the collection test above. When
    /// `fencing_first` is set, the seed is searched with the very same
    /// constructor the fixture uses, so the found seed provably reveals
    /// the Fencing round space in round 1 of the fixture game.
    fn game_with_a144_in_hand(fencing_first: bool) -> (Game, Config, Vec<Vec<String>>) {
        let mut definitions = vec![card_definition()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            for i in 0..28 {
                definitions.push(CardDefinition {
                    use_limit: None,
                    id: format!("PAD_{kind:?}_{i}"),
                    kind,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: PostPlayDestination::PlayedArea,
                });
            }
        }
        let set = CardSet { definitions };
        let mut occupation_pads = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation && card.id != ID)
            .map(|card| card.id.clone());
        let mut minor_pads = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement)
            .map(|card| card.id.clone());
        let mut hands = vec![Vec::new(); 3];
        hands[0].push(ID.to_owned());
        hands[0].extend(occupation_pads.by_ref().take(6));
        hands[0].extend(minor_pads.by_ref().take(7));
        for hand in &mut hands[1..] {
            hand.extend(occupation_pads.by_ref().take(7));
            hand.extend(minor_pads.by_ref().take(7));
        }
        let seed = if fencing_first {
            (0..64)
                .find(|&seed| {
                    let config = Config {
                        players: 3,
                        seed,
                        ..Config::default()
                    };
                    Game::with_cards_and_hands_with_start_player(
                        config,
                        set.clone(),
                        hands.clone(),
                        0,
                    )
                    .expect("seed-search construction")
                    .available_spaces()
                    .contains(&Space::Fencing)
                })
                .expect("a round-one Fencing seed")
        } else {
            144
        };
        let config = Config {
            players: 3,
            seed,
            ..Config::default()
        };
        let game = Game::with_cards_and_hands_with_start_player(
            config.clone(),
            set,
            hands.clone(),
            0,
        )
        .expect("3-player game with A144 in hand");
        (game, config, hands)
    }

    /// Place A144 into `seat`'s played area with a full pool, preserving
    /// card-zone uniqueness (the direct-settle fixture shape).
    fn put_a144_in_play_with_pool(game: &mut Game, seat: usize) {
        for hand in &mut game.cards.hands {
            hand.retain(|card| card != ID);
        }
        game.cards.undealt.retain(|card| card != ID);
        if !game.public.players[seat]
            .played_cards
            .iter()
            .any(|card| card == ID)
        {
            game.public.players[seat].played_cards.push(ID.to_owned());
            game.public.players[seat].card_points += card_definition().points;
        }
        game.public
            .card_accumulations
            .entry(seat)
            .or_default()
            .insert(
                ID.to_owned(),
                [(Good::Reed, 3), (Good::Clay, 4)].into_iter().collect(),
            );
    }

    fn push_pasture(game: &mut Game, seat: usize, id: u8, cell: usize) {
        game.public.players[seat].pastures.push(Pasture {
            id,
            cells: vec![cell],
            animal: None,
            quantity: 0,
        });
    }

    fn plow(game: &mut Game, seat: usize, cell: usize) {
        game.public.players[seat].farm[cell].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
    }

    // ---------------- live play ----------------

    #[test]
    fn a144_play_places_the_pool_on_the_card_from_the_general_supply() {
        let (mut game, _config, _hands) = game_with_a144_in_hand(false);
        assert_eq!(game.public.active_player, 0);
        let owner_before = game.public.players[0].supply.clone();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: ID.to_owned(),
            },
        })
        .expect("playing the free A144 occupation must succeed");
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|card| card == ID));
        assert!(!game.cards.hands[0].iter().any(|card| card == ID));
        assert_eq!(
            pool_of(&game, 0),
            (3, 4),
            "the printed deposit (3 reed, 4 clay) sits on the card"
        );
        // The deposit comes from the general supply, not the owner's stock:
        // the owner's supplies are untouched by the play itself.
        assert_eq!(game.public.players[0].supply.reed, owner_before.reed);
        assert_eq!(game.public.players[0].supply.clay, owner_before.clay);
        assert_eq!(game.public.players[0].supply.food, owner_before.food);
        assert_eq!(game.public.active_player, 1, "the turn passes on");
        game.validate().expect("state stays valid after playing A144");
        // Save / load round-trips the pool exactly.
        let saved = game.save_json().expect("save");
        assert_eq!(Game::load_json(&saved).unwrap().public, game.public);
    }

    // ---------------- settlement (direct) ----------------

    #[test]
    fn a144_settle_pays_each_pool_on_its_own_milestone_crossing() {
        let (mut game, _config, _hands) = game_with_a144_in_hand(false);
        put_a144_in_play_with_pool(&mut game, 0);

        // Contract case A144-claim: seat 1 crosses to 3 pastures after the
        // deposit. Seat 1 takes exactly the reed pool; the clay pool and
        // every other seat are untouched.
        let before = snapshot(&game);
        for (id, cell) in [(1u8, 6usize), (2, 7), (3, 8)] {
            push_pasture(&mut game, 1, id, cell);
        }
        let reed_before = game.public.players[1].supply.reed;
        settle(&mut game, &before);
        assert_eq!(game.public.players[1].supply.reed, reed_before + 3);
        assert_eq!(pool_of(&game, 0), (0, 4), "the clay pool stays for its milestone");
        assert_eq!(game.public.players[0].supply.reed, 0);
        assert_eq!(game.public.players[2].supply.reed, 0);

        // The pool is spent: a later crossing by another seat gains nothing.
        let before = snapshot(&game);
        push_pasture(&mut game, 2, 4, 6);
        push_pasture(&mut game, 2, 5, 7);
        push_pasture(&mut game, 2, 6, 8);
        settle(&mut game, &before);
        assert_eq!(game.public.players[2].supply.reed, 0, "reed pool already claimed");

        // Contract case A144-claim (fields half): seat 2 crosses to 5 field
        // tiles and takes exactly the clay pool.
        let before = snapshot(&game);
        for cell in 10..15 {
            plow(&mut game, 2, cell);
        }
        let clay_before = game.public.players[2].supply.clay;
        settle(&mut game, &before);
        assert_eq!(game.public.players[2].supply.clay, clay_before + 4);
        assert_eq!(pool_of(&game, 0), (0, 0), "both pools are spent");
        assert!(
            !game.public.card_accumulations.contains_key(&0),
            "empty pool entries are removed from the ledger"
        );
    }

    #[test]
    fn a144_settle_is_not_retroactive_and_the_owner_may_claim_after_play() {
        let (mut game, _config, _hands) = game_with_a144_in_hand(false);
        // Seat 1 already stands at both thresholds when the card is played
        // (contract case A144-not-retroactive): further growth past the
        // thresholds must never pay out for those milestones.
        for (id, cell) in [(1u8, 6usize), (2, 7), (3, 8)] {
            push_pasture(&mut game, 1, id, cell);
        }
        for cell in 10..15 {
            plow(&mut game, 1, cell);
        }
        put_a144_in_play_with_pool(&mut game, 0);
        let before = snapshot(&game);
        push_pasture(&mut game, 1, 4, 9);
        plow(&mut game, 1, 9);
        settle(&mut game, &before);
        assert_eq!(game.public.players[1].supply.reed, 0);
        assert_eq!(game.public.players[1].supply.clay, 0);
        assert_eq!(pool_of(&game, 0), (3, 4), "retroactive growth claims nothing");

        // The owner crossing a threshold after playing claims normally
        // (the printed 「達成したプレイヤー」 has no owner exclusion).
        let before = snapshot(&game);
        for (id, cell) in [(5u8, 6usize), (6, 7), (7, 8)] {
            push_pasture(&mut game, 0, id, cell);
        }
        settle(&mut game, &before);
        assert_eq!(game.public.players[0].supply.reed, 3);
        assert_eq!(pool_of(&game, 0), (0, 4));
    }

    #[test]
    fn a144_first_crossing_in_seat_order_wins_a_simultaneous_crossing() {
        let (mut game, _config, _hands) = game_with_a144_in_hand(false);
        put_a144_in_play_with_pool(&mut game, 0);
        // Both seats cross between the same pair of snapshots (a round-start
        // effect reaching several farms at once): the deterministic seat
        // order pays the lower seat and the later seat gets nothing.
        let before = snapshot(&game);
        for seat in [1usize, 2] {
            for (id, cell) in [(1u8, 6usize), (2, 7), (3, 8)] {
                push_pasture(&mut game, seat, id, cell);
            }
        }
        settle(&mut game, &before);
        assert_eq!(game.public.players[1].supply.reed, 3);
        assert_eq!(game.public.players[2].supply.reed, 0);
        assert_eq!(pool_of(&game, 0), (0, 4));
    }

    // ---------------- integrated play through the engine ----------------

    #[test]
    fn a144_reaches_both_milestones_through_real_worker_actions() {
        let (mut game, _config, _hands) = game_with_a144_in_hand(true);
        assert!(
            game.available_spaces().contains(&Space::Fencing),
            "fixture must reveal Fencing in round 1"
        );
        for player in &mut game.public.players {
            player.supply.food = 10;
        }
        game.public.players[1].supply.wood = 30;
        let work = |game: &mut Game, seat: usize, space: Space, detail: Detail| {
            assert_eq!(game.public.active_player, seat, "turn order before {space:?}");
            game.apply(Action { space, detail })
                .unwrap_or_else(|err| panic!("seat {seat} playing {space:?}: {err}"));
        };

        // Round 1: seat 0 plays A144; seat 1 fences a first pasture and
        // plows a first field tile.
        work(&mut game, 0, Space::Lessons, Detail::PlayOccupation { card_id: ID.into() });
        assert_eq!(pool_of(&game, 0), (3, 4));
        work(&mut game, 1, Space::Fencing, Detail::Fence { pastures: vec![vec![1]] });
        work(&mut game, 2, Space::DayLaborer, Detail::None);
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::Farmland, Detail::Plow { cell: 10 });
        work(&mut game, 2, Space::Fishing, Detail::None);

        // Round 2: second pasture (adjacent) and second field tile.
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::Fencing, Detail::Fence { pastures: vec![vec![2]] });
        work(&mut game, 2, Space::DayLaborer, Detail::None);
        work(&mut game, 0, Space::Grove, Detail::None);
        work(&mut game, 1, Space::Farmland, Detail::Plow { cell: 11 });
        work(&mut game, 2, Space::Fishing, Detail::None);
        assert_eq!(game.public.players[1].pastures.len(), 2);
        assert_eq!(pool_of(&game, 0), (3, 4), "no claim before a threshold is reached");

        // Round 3: the third pasture crosses 3 pastures mid-action and the
        // settle hook pays the reed pool to seat 1 (not the owner).
        let reed_before = game.public.players[1].supply.reed;
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::Fencing, Detail::Fence { pastures: vec![vec![3]] });
        assert_eq!(game.public.players[1].pastures.len(), 3);
        assert_eq!(
            game.public.players[1].supply.reed,
            reed_before + 3,
            "the seat crossing 3 pastures gains the 3 placed reed"
        );
        assert_eq!(game.public.players[0].supply.reed, 0, "the owner gains no reed");
        assert_eq!(pool_of(&game, 0), (0, 4), "the clay pool waits for 5 field tiles");
        work(&mut game, 2, Space::DayLaborer, Detail::None);
        work(&mut game, 0, Space::Grove, Detail::None);
        work(&mut game, 1, Space::Farmland, Detail::Plow { cell: 12 });
        work(&mut game, 2, Space::Fishing, Detail::None);

        // Round 4 (harvest at its end): fourth field tile.
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::Farmland, Detail::Plow { cell: 13 });
        work(&mut game, 2, Space::DayLaborer, Detail::None);
        work(&mut game, 0, Space::Grove, Detail::None);
        work(&mut game, 1, Space::Hollow, Detail::None);
        work(&mut game, 2, Space::Fishing, Detail::None);
        assert_eq!(game.public.round, 5, "round 4 harvest resolves inside apply");
        assert_eq!(game.public.players[1].farm_fields(), 4);

        // Round 5: the fifth field tile crosses 5 and pays the clay pool.
        let clay_before = game.public.players[1].supply.clay;
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::Farmland, Detail::Plow { cell: 14 });
        assert_eq!(game.public.players[1].farm_fields(), 5);
        assert_eq!(
            game.public.players[1].supply.clay,
            clay_before + 4,
            "the seat crossing 5 field tiles gains the 4 placed clay"
        );
        assert_eq!(pool_of(&game, 0), (0, 0), "both pools are spent");
        work(&mut game, 2, Space::DayLaborer, Detail::None);
        work(&mut game, 0, Space::Grove, Detail::None);
        work(&mut game, 1, Space::Hollow, Detail::None);
        work(&mut game, 2, Space::Fishing, Detail::None);
        // The whole game validates. (No save/load round-trip here: the
        // fixture seeds food/wood directly after construction, outside the
        // event log, and `load_json` replays the log from the construction
        // snapshot and rejects that mismatch. The round-trip itself is
        // covered by the live-play test above, which needs no seeding; the
        // settle gains here run inside the ordinary apply funnel that
        // replay also drives.)
        game.validate().expect("integrated A144 game stays valid");
    }

    #[test]
    fn a144_real_rival_milestones_precede_round_end_and_survive_replay() {
        use crate::pending::{PendingResolution, Transition};
        use crate::returning_home::{
            is_returning_home_choice_offer, ReturningHomeResolution,
        };
        use Space::*;

        let set = card_set_for_game(3, true);
        for id in [ID, "D107"] {
            assert!(set.definition(id).is_some(), "{id} must be in the 3p pool");
        }
        let mut hands = vec![vec![ID.to_owned()], vec![], vec!["D107".to_owned()]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set.definitions.iter().filter(|d| {
                d.kind == kind && d.id != ID && d.id != "D107"
            });
            for hand in &mut hands {
                let have = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|d| d.kind == kind))
                    .count();
                hand.extend(pool.by_ref().take(7 - have).map(|d| d.id.clone()));
            }
        }
        let mut game = (0..64)
            .find_map(|seed| {
                let candidate = Game::with_cards_and_hands_with_start_player(
                    Config {
                        players: 3,
                        seed,
                        ..Config::default()
                    },
                    set.clone(),
                    hands.clone(),
                    0,
                )
                .unwrap();
                candidate.available_spaces().contains(&Fencing).then_some(candidate)
            })
            .expect("round-one Fencing seed");
        let work = |game: &mut Game, seat: usize, space: Space, detail: Detail| {
            assert_eq!(game.public.active_player, seat, "turn before {space:?}");
            game.apply(Action { space, detail })
                .unwrap_or_else(|err| panic!("round {} seat {seat} {space:?}: {err}", game.public.round));
        };
        let take = |game: &mut Game, seat, space| work(game, seat, space, Detail::None);
        let plow_rival = |game: &mut Game, cell| {
            work(game, 2, Farmland, Detail::Plow { cell });
        };
        work(&mut game, 0, Lessons, Detail::PlayOccupation { card_id: ID.into() });
        assert_eq!(pool_of(&game, 0), (3, 4));
        assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public, game.public);
        let mut forged = game.clone();
        forged.public.card_accumulations.get_mut(&0).unwrap().get_mut(ID).unwrap()
            .insert(Good::Reed, 30);
        assert_eq!(forged.state_hash(), game.state_hash());
        let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
        assert!(error.contains("saved A144"), "{error}");

        // Genuine forest/grove wood, distinct seat 1 pastures and seat 2 fields.
        take(&mut game, 1, Forest);
        take(&mut game, 2, Fishing);
        take(&mut game, 0, ClayPit);
        take(&mut game, 1, Grove);
        plow_rival(&mut game, 10);

        take(&mut game, 0, ClayPit);
        take(&mut game, 1, Forest);
        work(&mut game, 2, Lessons, Detail::PlayOccupation { card_id: "D107".into() });
        take(&mut game, 0, Fishing);
        work(&mut game, 1, Fencing, Detail::Fence { pastures: vec![vec![1], vec![2]] });
        plow_rival(&mut game, 11);
        assert_eq!(game.public.players[1].pastures.len(), 2);
        assert_eq!(pool_of(&game, 0), (3, 4));

        take(&mut game, 0, ClayPit);
        take(&mut game, 1, Forest);
        take(&mut game, 2, Fishing);
        take(&mut game, 0, Grove);
        let reed_before = game.public.players[1].supply.reed;
        work(&mut game, 1, Fencing, Detail::Fence { pastures: vec![vec![3]] });
        assert_eq!(game.public.players[1].pastures.len(), 3);
        assert_eq!(game.public.players[1].supply.reed, reed_before + 3);
        assert_eq!(pool_of(&game, 0), (0, 4));
        plow_rival(&mut game, 12);
        assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public, game.public);

        for (seat, space) in [(0, ClayPit), (1, Forest), (2, Fishing), (0, Grove), (1, DayLaborer)] {
            take(&mut game, seat, space);
        }
        plow_rival(&mut game, 13);
        assert_eq!(game.public.round, 5);
        assert_eq!(game.public.players[2].farm_fields(), 4);
        assert_eq!(game.public.players[2].supply.clay, 0);
        assert_eq!(pool_of(&game, 0), (0, 4));

        for (seat, space) in [(0, ClayPit), (1, Forest), (2, Fishing), (0, Grove), (1, DayLaborer)] {
            take(&mut game, seat, space);
        }
        assert_eq!(game.public.active_player, 2);
        let Transition::Paused(pending) = game
            .apply_with_decisions(Action { space: Farmland, detail: Detail::Plow { cell: 14 } })
            .unwrap()
        else {
            panic!("last worker's fifth field must pay clay before D107 is scheduled");
        };
        assert!(is_returning_home_choice_offer(&pending));
        assert_eq!(pending.player, 2);
        assert_eq!(game.public.players[2].farm_fields(), 5);
        assert_eq!(game.public.players[2].supply.clay, 4);
        assert_eq!(pool_of(&game, 0), (0, 0));
        for (choice, clay) in [(ReturningHomeResolution::Decline, 4), (ReturningHomeResolution::ChooseOption { index: 0 }, 0)] {
            let mut branch = game.clone();
            assert_eq!(
                branch.resolve_pending_and_resume(PendingResolution::Custom {
                    payload: serde_json::to_value(choice).unwrap(),
                }).unwrap(),
                Transition::Completed
            );
            assert_eq!(branch.public.round, 6);
            assert_eq!(branch.public.players[2].supply.clay, clay);
            assert_eq!(pool_of(&branch, 0), (0, 0));
            branch.validate().unwrap();
            assert_eq!(Game::load_json(&branch.save_json().unwrap()).unwrap().public, branch.public);
            let mut forged = branch.clone();
            forged.public.card_accumulations.entry(0).or_default().entry(ID.into()).or_default()
                .insert(Good::Clay, 4);
            assert_eq!(forged.state_hash(), branch.state_hash());
            let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
            assert!(error.contains("saved A144"), "{error}");
        }
    }

    #[test]
    fn a144_c018_real_free_plow_claims_the_fifth_field_and_replays() {
        use crate::engine::{AnytimePayload, FreeAction, Plant};
        use crate::model::Crop;
        use Space::*;

        let mut set = card_set_for_game(3, true);
        // If the normal verified pool excludes C018, the test uses its
        // canonical definition as an explicitly supplemental test deal.
        if set.definition("C018").is_none() {
            set.definitions.push(crate::cards::card_definition("C018").unwrap());
        }
        assert!(set.definition(ID).is_some());
        let mut hands = vec![vec![ID.to_owned()], vec!["C018".to_owned()], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set.definitions.iter().filter(|d| {
                d.kind == kind && d.id != ID && d.id != "C018"
            });
            for hand in &mut hands {
                let have = hand.iter()
                    .filter(|id| set.definition(id).is_some_and(|d| d.kind == kind))
                    .count();
                hand.extend(pool.by_ref().take(7 - have).map(|d| d.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config { players: 3, seed: 144, ..Config::default() },
            set, hands, 0,
        ).unwrap();
        let work = |game: &mut Game, seat: usize, space: Space, detail: Detail| {
            assert_eq!(game.public.active_player, seat);
            game.apply(Action { space, detail })
                .unwrap_or_else(|err| panic!("round {} seat {seat} {space:?}: {err}", game.public.round));
        };
        let take = |game: &mut Game, seat, space| work(game, seat, space, Detail::None);
        work(&mut game, 0, Lessons, Detail::PlayOccupation { card_id: ID.into() });
        take(&mut game, 1, Forest);
        take(&mut game, 2, Fishing);
        take(&mut game, 0, ClayPit);
        work(&mut game, 1, MeetingPlace, Detail::PlayMinor { card_id: "C018".into() });
        take(&mut game, 2, DayLaborer);
        for cell in [10, 11, 12, 13] {
            take(&mut game, 1, GrainSeeds);
            take(&mut game, 2, Fishing);
            take(&mut game, 0, ClayPit);
            work(&mut game, 1, Farmland, Detail::Plow { cell });
            take(&mut game, 2, DayLaborer);
            take(&mut game, 0, Forest);
        }
        while game.public.players[1].supply.grain < 3 {
            assert!(game.public.round < 12);
            take(&mut game, 1, GrainSeeds);
            take(&mut game, 2, Fishing);
            take(&mut game, 0, ClayPit);
            take(&mut game, 1, DayLaborer);
            take(&mut game, 2, Grove);
            take(&mut game, 0, Forest);
        }
        assert_eq!(game.public.players[1].farm_fields(), 4);
        work(&mut game, 1, GrainUtilization, Detail::Sow {
            plantings: [10, 11, 12].into_iter().map(|cell| Plant {
                cell, crop: Crop::Grain, extra: false,
            }).collect(),
            bake: 0,
        });
        take(&mut game, 2, Fishing);
        take(&mut game, 0, ClayPit);
        let action = FreeAction::CardAnytime {
            card_id: "C018".into(),
            effect_index: 0,
            payload: AnytimePayload::FieldClearAndPlow {
                clear_field: 10, plow_cell: 14,
            },
        };
        assert_eq!(pool_of(&game, 0), (3, 4));
        assert!(game.legal_anytime_actions(1).contains(&action));
        let clay = game.public.players[1].supply.clay;
        let workers = game.public.workers_placed[1];
        game.apply_free(1, action).unwrap();
        assert_eq!(game.public.players[1].farm_fields(), 5);
        assert_eq!(game.public.players[1].supply.clay, clay + 4);
        assert_eq!(game.public.workers_placed[1], workers);
        assert_eq!(pool_of(&game, 0), (3, 0));
        game.validate().unwrap();
        assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public, game.public);
    }

    #[test]
    fn a144_a017_real_pending_plow_claims_only_on_confirmation() {
        use crate::engine::AnimalPlan;
        use crate::model::Animal;
        use crate::pending::{PendingKind, PendingResolution, Transition};
        use Space::*;

        let mut set = card_set_for_game(3, true);
        if set.definition("A017").is_none() {
            // Canonical supplemental test deal if A017 is excluded from the pool.
            set.definitions.push(crate::cards::card_definition("A017").unwrap());
        }
        let mut hands = vec![vec![ID.to_owned()], vec!["A017".to_owned()], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set.definitions.iter().filter(|d| {
                d.kind == kind && d.id != ID && d.id != "A017"
            });
            for hand in &mut hands {
                let have = hand.iter()
                    .filter(|id| set.definition(id).is_some_and(|d| d.kind == kind))
                    .count();
                hand.extend(pool.by_ref().take(7 - have).map(|d| d.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config { players: 3, seed: 144, ..Config::default() },
            set, hands, 0,
        ).unwrap();
        let work = |game: &mut Game, seat: usize, space: Space, detail: Detail| {
            assert_eq!(game.public.active_player, seat);
            game.apply(Action { space, detail })
                .unwrap_or_else(|err| panic!("round {} seat {seat} {space:?}: {err}", game.public.round));
        };
        let take = |game: &mut Game, seat, space| work(game, seat, space, Detail::None);
        work(&mut game, 0, Lessons, Detail::PlayOccupation { card_id: ID.into() });
        take(&mut game, 1, Forest);
        take(&mut game, 2, Fishing);
        take(&mut game, 0, ClayPit);
        work(&mut game, 1, MeetingPlace, Detail::PlayMinor { card_id: "A017".into() });
        take(&mut game, 2, DayLaborer);
        for cell in [10, 11, 12, 13] {
            work(&mut game, 1, Farmland, Detail::Plow { cell });
            let market = game.legal_spaces().contains(&SheepMarket);
            if market {
                let n = game.public.animal_accumulations[&SheepMarket];
                work(&mut game, 2, SheepMarket, Detail::Animals(AnimalPlan::discard_all(Animal::Sheep, n)));
            } else {
                take(&mut game, 2, Fishing);
            }
            take(&mut game, 0, ClayPit);
            take(&mut game, 1, DayLaborer);
            take(&mut game, 2, if market { Fishing } else { ReedBank });
            take(&mut game, 0, Forest);
        }
        assert_eq!(game.public.players[1].farm_fields(), 4);
        assert_eq!(pool_of(&game, 0), (3, 4));
        assert_eq!(game.public.animal_accumulations[&SheepMarket], 1);
        let mut plan = AnimalPlan::discard_all(Animal::Sheep, 0);
        plan.pet = true;
        let Transition::Paused(offer) = game.apply_with_decisions(Action {
            space: SheepMarket,
            detail: Detail::Animals(plan),
        }).unwrap() else {
            panic!("A017 must offer the optional field");
        };
        assert_eq!(offer.player, 1);
        let PendingKind::PlowFields { source_card, valid_sites, .. } = &offer.kind else {
            panic!("A017 field offer expected");
        };
        assert_eq!(source_card, "A017");
        let index = valid_sites.iter().position(|&cell| cell == 14).unwrap();
        let clay = game.public.players[1].supply.clay;
        assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public, game.public);
        for confirmed in [false, true] {
            let mut branch = game.clone();
            let site_indices = if confirmed { vec![index] } else { vec![] };
            assert_eq!(branch.resolve_pending_and_resume(PendingResolution::PlowFields {
                site_indices,
            }).unwrap(), Transition::Completed);
            assert_eq!(branch.public.players[1].farm_fields(), if confirmed { 5 } else { 4 });
            assert_eq!(branch.public.players[1].supply.clay, clay + if confirmed { 4 } else { 0 });
            assert_eq!(pool_of(&branch, 0), (3, if confirmed { 0 } else { 4 }));
            branch.validate().unwrap();
            assert_eq!(Game::load_json(&branch.save_json().unwrap()).unwrap().public, branch.public);
        }
    }

    #[test]
    fn a144_real_last_harvest_worker_preview_has_the_same_milestone_receipt() {
        use Space::*;
        let set = card_set_for_game(3, true);
        let mut hands = vec![vec![ID.to_owned()], vec![], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set.definitions.iter().filter(|d| d.kind == kind && d.id != ID);
            for (seat, hand) in hands.iter_mut().enumerate() {
                let fixed = seat == 0 && kind == CardKind::Occupation;
                hand.extend(pool.by_ref().take(if fixed { 6 } else { 7 }).map(|d| d.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config { players: 3, seed: 144, ..Config::default() },
            set, hands, 0,
        ).unwrap();
        let take = |game: &mut Game, seat, space| {
            assert_eq!(game.public.active_player, seat);
            game.apply(Action { space, detail: Detail::None }).unwrap();
        };
        for round in 1..=7 {
            if round == 1 {
                game.apply(Action {
                    space: Lessons,
                    detail: Detail::PlayOccupation { card_id: ID.into() },
                }).unwrap();
            } else {
                take(&mut game, 0, ReedBank);
            }
            for (seat, space) in [(1, Forest), (2, Fishing), (0, ClayPit), (1, Grove)] {
                take(&mut game, seat, space);
            }
            if round == 7 {
                break;
            }
            if round <= 4 {
                assert_eq!(game.public.active_player, 2);
                game.apply(Action {
                    space: Farmland,
                    detail: Detail::Plow { cell: 9 + round as usize },
                }).unwrap();
            } else {
                take(&mut game, 2, DayLaborer);
            }
        }
        assert_eq!(game.public.round, 7);
        assert_eq!(game.public.active_player, 2);
        assert!(game.will_harvest_after_work());
        assert_eq!(game.public.players[2].farm_fields(), 4);
        assert_eq!(pool_of(&game, 0), (3, 4));
        let action = Action { space: Farmland, detail: Detail::Plow { cell: 14 } };
        let saved = game.save_json().unwrap();
        let clay = game.public.players[2].supply.clay;
        let projection = game.preview_harvest(&action, None).unwrap();
        assert_eq!(projection.players[2].farm_fields(), 5);
        assert_eq!(projection.players[2].supply.clay, clay + 4);
        assert_eq!(
            projection.card_accumulations.get(&0).unwrap().get(ID).unwrap().get(&Good::Clay),
            None
        );
        assert_eq!(game.save_json().unwrap(), saved);
        game.apply(action).unwrap();
        assert_eq!(game.public.round, 8);
        assert_eq!(game.public.players[2].supply.clay, clay + 4);
        assert_eq!(pool_of(&game, 0), (3, 0));
        assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public, game.public);
    }
}
