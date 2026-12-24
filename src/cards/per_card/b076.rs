// B076 天井 (Ceilings) - per-card definition (Issue #3110, wave 2).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (ledger `card_text` in data/bga-card-base-ledger.csv, read in
// our own words): a minor improvement costing 1 clay, playable once the
// owner has played at least 1 occupation. On play, 1 wood is placed on each
// of the next 5 round spaces; the owner gains that wood at the start of the
// corresponding round. The next time the owner renovates, every wood this
// card placed on future round spaces is removed instead.
//
// Cost/prerequisite/points agree between the ledger row (clay:1, occupation
// count 1, 0 printed points) and data/bga-card-specs/B076.json. The card
// stays in the owner's played area (spec post_play, corrected in Issue
// #715: the pass-left move belongs only to the per-deck cards 001-009).
//
// The placement half rides the existing vocabulary shared with B044/B046:
// `OnPlayPlaceOnRoundSpaces` with the offsets 1..=5 and a single uniform
// wood payload, paired with `StartRoundCollectOwnRoundSpace` for the
// per-round collection. Rounds past the last one (14) are dropped by the
// shared `RoundSpaceTargets::resolve` / schedule rules
// (docs/vocab-design/future-round-deliveries.md, Official Revised Rules
// p.9-10 as cited in the spec references), so a late play simply schedules
// fewer placements.
//
// The cancellation half had no vocabulary, so this wave adds the minimal
// tail variant `CardEffect::AfterRenovationCancelOwnRoundSpaceDeliveries`:
// fired from the same ClayConstruction After scan as `AfterRenovationGain`
// (worker renovations and free renovations alike), and removing only the
// entries tagged with this card's id from the owner's public schedule
// (`Player::round_space_deliveries`), so other cards' deliveries on the
// same rounds survive. The spec JSON and ledger status stay untouched in
// this wave slice, as with the neighbouring per-card files.
// Spec: data/bga-card-specs/B076.json. Test contract:
// data/bga-card-tests/B076.json (B076-normal / B076-cancel-on-renovation).

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination, RoundSpaceTargets,
};
use crate::model::{Good, RoundSpacePayload};

/// Returns the CardDefinition for B076 天井 (Ceilings).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B076".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Clay, 1)],
        points: 0,
        effects: vec![
            // Printed prerequisite: at least 1 played occupation.
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(1),
            },
            // "Place 1 wood on each of the next 5 round spaces": a single
            // uniform payload over offsets 1..=5.
            CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::Offsets(vec![1, 2, 3, 4, 5]),
                payloads: vec![RoundSpacePayload::Good {
                    good: Good::Wood,
                    amount: 1,
                }],
                action: None,
                from_supply: false,
            },
            // "Gain that wood at the start of each round."
            CardEffect::StartRoundCollectOwnRoundSpace,
            // "When you next renovate, remove all wood this card placed on
            // the coming rounds."
            CardEffect::AfterRenovationCancelOwnRoundSpaceDeliveries,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_events::{dispatch_after_clay_construction, dispatch_play, dispatch_start_round};
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, play, verified_band_a_cards,
        verified_band_b_cards, verified_basic_card_set, CardDefinition, CardEffect, CardKind,
        CardRequirement, CardSet, CardState, PostPlayDestination, RoundSpaceTargets,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, House, Player, RoundCard, RoundSpacePayload, Space};
    use std::collections::{BTreeMap, BTreeSet};

    const ID: &str = "B076";
    const OCCUPATION: &str = "B076OCC";

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B076.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B076.json"
    ));

    /// A dummy occupation with no effects: it only satisfies the printed
    /// occupation-count prerequisite through `played_cards`, without adding
    /// triggered effects of its own to the fixtures below.
    fn dummy_occupation() -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: OCCUPATION.to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    fn set_with_occupation() -> CardSet {
        CardSet {
            definitions: vec![dummy_occupation(), card_definition()],
        }
    }

    fn player_with_occupation() -> Player {
        let mut player = Player::new(0, 0);
        player.played_cards.push(OCCUPATION.to_owned());
        player
    }

    fn wood(amount: u32) -> RoundSpacePayload {
        RoundSpacePayload::Good {
            good: Good::Wood,
            amount,
        }
    }

    /// Pays the printed `def.cost`, moves the card into the played area and
    /// runs the production on-play dispatch for a single player, mirroring
    /// the B046 harness in this directory.
    fn play_card_in_round(
        set: &CardSet,
        player: &mut Player,
        card_id: &str,
        round: u8,
    ) -> Result<(), String> {
        let def = set
            .definition(card_id)
            .ok_or_else(|| format!("missing card {card_id}"))?;
        if !can_play(set, def, player, round, 0) {
            return Err(format!("cannot play {card_id}"));
        }
        for &(good, amount) in &def.cost {
            let cur = player.supply.get(good);
            player.supply.set(good, cur - amount);
        }
        player.played_cards.push(card_id.to_owned());
        let mut cards = CardState::default();
        let mut players = vec![player.clone()];
        let mut improvement_market = Vec::new();
        let mut delayed_well = BTreeMap::new();
        let used_spaces = BTreeSet::new();
        let mut event_budget = 64;
        let mut card_uses = BTreeMap::new();
        let mut card_uses_game = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_play(
            set,
            0,
            card_id,
            0,
            &mut cards,
            &mut players,
            &mut improvement_market,
            &mut delayed_well,
            round,
            &used_spaces,
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            false,
        )?;
        *player = players.into_iter().next().unwrap();
        Ok(())
    }

    fn collect_round(set: &CardSet, player: &mut Player, round: u8) {
        let mut cards = CardState::default();
        let mut players = vec![player.clone()];
        let mut improvement_market = Vec::new();
        let mut delayed_well = BTreeMap::new();
        let used_spaces = BTreeSet::new();
        let mut accumulations = BTreeMap::new();
        let mut event_budget = 64;
        let mut card_uses = BTreeMap::new();
        let mut card_uses_game = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            set,
            &mut players,
            &mut cards,
            &mut improvement_market,
            &mut delayed_well,
            round,
            &used_spaces,
            &mut accumulations,
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            &[],
        )
        .unwrap();
        *player = players.into_iter().next().unwrap();
    }

    /// Drive the production renovation dispatcher for `actor`: `previous`
    /// is the pre-action snapshot the engine threads through the
    /// clay-construction After scan, `house_after` the post-action material.
    fn dispatch_renovation_for(
        set: &CardSet,
        actor: usize,
        previous: &Player,
        house_after: House,
        round: u8,
        mut players: Vec<Player>,
    ) -> Vec<Player> {
        players[actor] = previous.clone();
        players[actor].house = house_after;
        let mut cards = CardState::default();
        let mut market = Vec::new();
        let mut well = BTreeMap::new();
        let mut budget = 64u32;
        let mut uses = BTreeMap::new();
        let mut uses_game = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            set,
            actor,
            previous,
            None,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            round,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &mut uses_game,
            &BTreeMap::new(),
            &mut pending,
            false,
        )
        .expect("the renovation dispatch resolves");
        assert!(pending.is_none(), "the B076 cancellation never pauses");
        players
    }

    /// How many deliveries tagged `card_id` stand on `round`'s space.
    fn deliveries_for(player: &Player, card_id: &str, round: u8) -> usize {
        player
            .round_space_deliveries
            .get(&round)
            .map(|entries| {
                entries
                    .iter()
                    .filter(|delivery| delivery.card_id == card_id)
                    .count()
            })
            .unwrap_or(0)
    }

    #[test]
    fn b076_definition_matches_the_printed_card_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, ID);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Clay, 1)]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1),
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: RoundSpaceTargets::Offsets(vec![1, 2, 3, 4, 5]),
                    payloads: vec![wood(1)],
                    action: None,
                    from_supply: false,
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
                CardEffect::AfterRenovationCancelOwnRoundSpaceDeliveries,
            ]
        );
        assert_eq!(
            definition.effects[3].public_tag(),
            "after_renovation_cancel_own_round_space_deliveries"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B076 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "天井");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(spec["play"]["cost"], serde_json::json!([{ "good": "clay", "amount": 1 }]));
        assert_eq!(
            spec["play"]["prerequisites"],
            serde_json::json!([{ "predicate": "occupation_count", "params": { "min": 1 } }])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("B076 contract JSON");
        let cases: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(cases, vec!["B076-normal", "B076-cancel-on-renovation"]);
        // B076-normal: played in round 1, each of rounds 2..=6 gains 1 wood.
        assert_eq!(
            contract["cases"][0]["expected"],
            serde_json::json!({
                "wood_gained_round_2": 1,
                "wood_gained_round_3": 1,
                "wood_gained_round_4": 1,
                "wood_gained_round_5": 1,
                "wood_gained_round_6": 1,
            })
        );
        // B076-cancel-on-renovation: all remaining scheduled wood is removed.
        assert_eq!(contract["cases"][1]["expected"]["future_wood_cancelled"], true);
    }

    #[test]
    fn b076_is_collected_exactly_once_and_dealt_at_every_player_count() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == ID)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());

        // build.rs collects this file into `all_per_card_definitions()`,
        // which `verified_band_a_cards` chains; the band-B pool chains no
        // per-card definitions.
        assert!(verified_band_a_cards().iter().any(|card| card.id == ID));
        assert!(
            !verified_band_b_cards().iter().any(|card| card.id == ID),
            "verified_band_b_cards chains no per-card definitions"
        );

        let registry = crate::registry::build_default_registry().expect("default registry");
        let card = registry
            .get_by_external(ID)
            .expect("B076 must stay catalogued in the default registry");
        assert_eq!(
            card.to_card_definition(),
            card_definition(),
            "registry projection keeps the printed definition"
        );
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(ID).is_some(),
                "B076 is dealt at {players} players"
            );
        }
    }

    #[test]
    fn b076_prerequisite_and_clay_cost_gate_the_play() {
        let set = set_with_occupation();
        let def = set.definition(ID).expect("B076 in the set");

        // No played occupation: refused even with the clay in stock.
        let mut no_occupation = Player::new(0, 0);
        no_occupation.supply.clay = 1;
        assert!(
            !can_play(&set, def, &no_occupation, 1, 0),
            "the printed prerequisite needs 1 played occupation"
        );

        // Occupation played but the printed 1-clay cost unpaid: refused.
        let no_clay = player_with_occupation();
        assert!(!can_play(&set, def, &no_clay, 1, 0), "the printed cost is 1 clay");

        // Both satisfied: playable, and the legacy play path pays the clay
        // and moves the card into the played area.
        let mut player = player_with_occupation();
        player.supply.clay = 1;
        assert!(can_play(&set, def, &player, 1, 0));
        let mut hand = vec![ID.to_owned()];
        play(
            &set,
            &mut hand,
            &mut player,
            ID,
            CardKind::MinorImprovement,
            1,
            0,
        )
        .expect("the legacy play must succeed");
        assert_eq!(player.supply.clay, 0, "the printed 1 clay is paid");
        assert!(player.played_cards.iter().any(|id| id == ID));
        assert!(hand.is_empty());

        // A refused legacy play changes nothing.
        let mut refused = player_with_occupation();
        let before = refused.clone();
        let mut hand = vec![ID.to_owned()];
        let result = play(
            &set,
            &mut hand,
            &mut refused,
            ID,
            CardKind::MinorImprovement,
            1,
            0,
        );
        assert!(result.is_err());
        assert_eq!(refused, before, "nothing changes on a refused play");
        assert_eq!(hand, vec![ID.to_owned()], "the card stays in hand");
    }

    /// Contract `B076-normal`: played in round 1, 1 wood stands on each of
    /// the round 2..=6 spaces and is gained at each of those round starts.
    #[test]
    fn b076_normal_places_one_wood_on_the_next_five_rounds_and_collects_each() {
        let set = set_with_occupation();
        let mut player = player_with_occupation();
        player.supply.clay = 1;
        play_card_in_round(&set, &mut player, ID, 1).expect("B076 play must succeed");
        assert_eq!(player.supply.wood, 0, "the placement grants nothing yet");

        let marked: Vec<u8> = player.round_space_deliveries.keys().copied().collect();
        assert_eq!(marked, vec![2, 3, 4, 5, 6]);
        for round in [2_u8, 3, 4, 5, 6] {
            assert_eq!(deliveries_for(&player, ID, round), 1, "round {round}");
            assert_eq!(
                player.round_space_deliveries[&round][0].payload,
                wood(1),
                "round {round} holds the printed 1 wood"
            );
        }

        for round in [2_u8, 3, 4, 5, 6] {
            collect_round(&set, &mut player, round);
            assert_eq!(
                player.supply.wood,
                u32::from(round - 1),
                "round {round} start delivers its wood"
            );
            assert_eq!(deliveries_for(&player, ID, round), 0, "consumed");
        }
        assert!(player.round_space_deliveries.is_empty());
    }

    /// Playing late in the game schedules only the rounds that still exist:
    /// round 12 marks only rounds 13 and 14, round 14 marks nothing (and
    /// the play itself still resolves).
    #[test]
    fn b076_late_play_places_only_on_rounds_that_still_exist() {
        let set = set_with_occupation();

        let mut late = player_with_occupation();
        late.supply.clay = 1;
        play_card_in_round(&set, &mut late, ID, 12).expect("round 12 play succeeds");
        let marked: Vec<u8> = late.round_space_deliveries.keys().copied().collect();
        assert_eq!(marked, vec![13, 14], "rounds past 14 are discarded");
        collect_round(&set, &mut late, 13);
        collect_round(&set, &mut late, 14);
        assert_eq!(late.supply.wood, 2);
        assert!(late.round_space_deliveries.is_empty());

        let mut last = player_with_occupation();
        last.supply.clay = 1;
        play_card_in_round(&set, &mut last, ID, 14).expect("round 14 play succeeds");
        assert!(last.round_space_deliveries.is_empty());
    }

    /// Contract `B076-cancel-on-renovation`: the owner's next renovation
    /// (a house-material change) removes every delivery this card placed,
    /// while another card's delivery on the same round survives. Room work
    /// without a material change and another player's renovation remove
    /// nothing.
    #[test]
    fn b076_contract_cancel_on_renovation_removes_only_its_own_deliveries() {
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let mut owner = Player::new(0, 0);
        owner.played_cards.push(ID.to_owned());
        owner.house = House::Wood;
        for round in [4_u8, 5, 6] {
            owner.schedule_round_space_delivery(round, ID, wood(1));
        }
        owner.schedule_round_space_delivery(
            5,
            "A044",
            RoundSpacePayload::Good {
                good: Good::Food,
                amount: 1,
            },
        );

        // Wood -> clay in round 3: this card's remaining wood is removed,
        // the other card's food on round 5 stays, and nothing is granted.
        let players = dispatch_renovation_for(
            &set,
            0,
            &owner,
            House::Clay,
            3,
            vec![owner.clone(), Player::new(1, 0)],
        );
        let renovated = &players[0];
        assert_eq!(renovated.house, House::Clay);
        assert_eq!(renovated.supply.wood, 0, "removal never grants the wood");
        for round in [4_u8, 5, 6] {
            assert_eq!(deliveries_for(renovated, ID, round), 0, "round {round}: B076 wood removed");
        }
        assert_eq!(
            deliveries_for(renovated, "A044", 5),
            1,
            "another card's delivery on the same round survives"
        );
        assert_eq!(renovated.round_space_deliveries.len(), 1);

        // No material change (adding rooms): the deliveries remain.
        let players = dispatch_renovation_for(
            &set,
            0,
            &owner,
            House::Wood,
            3,
            vec![owner.clone(), Player::new(1, 0)],
        );
        for round in [4_u8, 5, 6] {
            assert_eq!(deliveries_for(&players[0], ID, round), 1, "round {round}");
        }

        // Another player's renovation does not touch the owner's schedule.
        let mut other = Player::new(1, 0);
        other.house = House::Wood;
        let other_previous = other.clone();
        let players = dispatch_renovation_for(
            &set,
            1,
            &other_previous,
            House::Clay,
            3,
            vec![owner.clone(), other],
        );
        for round in [4_u8, 5, 6] {
            assert_eq!(
                deliveries_for(&players[0], ID, round),
                1,
                "round {round}: the owner's wood survives"
            );
        }
    }

    /// Live path: with B076 in front of seat 0 and its wood standing on the
    /// round 12..=14 spaces, the owner's HouseRedevelopment renovation
    /// removes exactly those markers (the other seat's schedule and another
    /// card's marker on the same round are untouched).
    #[test]
    fn b076_live_renovation_clears_the_remaining_wood() {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 76,
                ..Config::default()
            },
            set,
        )
        .expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != ID);
        }
        game.cards.undealt.retain(|id| id != ID);
        game.public.players[0].played_cards.push(ID.to_owned());
        game.public.players[0].card_points += card_definition().points;

        // Reveal through round 11 (HouseRedevelopment included) while keeping
        // the revealed/hidden partition exact, as in the A072 fixture.
        let mut revealed = game.public.revealed.clone();
        for round_card in RoundCard::ALL {
            if revealed.len() >= 11 {
                break;
            }
            if !revealed.contains(&round_card) {
                revealed.push(round_card);
            }
        }
        game.public.revealed = revealed.clone();
        game.hidden_round_deck
            .retain(|card| !revealed.contains(card));
        game.public.round = 11;

        for round in [12_u8, 13, 14] {
            game.public.players[0]
                .schedule_round_space_delivery(round, ID, wood(1));
        }
        game.public.players[0].schedule_round_space_delivery(
            12,
            "A044",
            RoundSpacePayload::Good {
                good: Good::Food,
                amount: 1,
            },
        );
        game.public.players[1]
            .schedule_round_space_delivery(12, ID, wood(1));

        game.public.players[0].supply.clay = 2;
        game.public.players[0].supply.reed = 1;
        game.public.active_player = 0;
        game.apply(Action {
            space: Space::HouseRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        })
        .expect("the renovation must succeed");

        let owner = &game.public.players[0];
        assert_eq!(owner.house, House::Clay);
        assert_eq!(owner.supply.clay, 0, "the renovation payment still runs");
        assert_eq!(owner.supply.reed, 0);
        for round in [12_u8, 13, 14] {
            assert_eq!(
                deliveries_for(owner, ID, round),
                0,
                "round {round}: the remaining wood is removed"
            );
        }
        assert_eq!(
            deliveries_for(owner, "A044", 12),
            1,
            "another card's marker on the same round survives"
        );
        assert_eq!(
            deliveries_for(&game.public.players[1], ID, 12),
            1,
            "the other seat's schedule is untouched"
        );
        assert!(game.pending().is_none());
        game.validate().expect("state stays valid after the renovation");
    }
}
