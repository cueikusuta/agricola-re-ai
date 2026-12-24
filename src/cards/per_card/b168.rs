// B168 牧畜の達人 (Pasture Master) - per-card definition (Issue #3156).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (ledger `card_text` in data/bga-card-base-ledger.csv, read in
// our own words): an occupation with no cost. Each time the owner renovates,
// the owner gains 2 food; additionally, for each pasture with a stable, the
// owner gains 1 additional animal of the species currently kept in that
// pasture.
//
// Cost/prerequisite/points agree between the ledger row (no cost, no
// prerequisite, 0 printed points) and data/bga-card-specs/B168.json. The food
// half is settled per docs/rule-decisions.md (2026-12-04): BGA priority over
// the Unofficial Compendium v4.1, which omits the food-2 clause. The ledger
// keeps `implementation_status: not_started` for this wave and the spec JSON
// must match the ledger (`scripts/validate_bga_card_specs.py`), so the status
// flip is left to the batch step that owns the ledger CSV.
//
// The two halves ride the existing ClayConstruction After scan vocabulary:
//
// 1. Food 2 per renovation — the shared `CardEffect::AfterRenovationGain`
//    (D081 屋根梯子's variant), gated by the shared
//    `renovation_qualifies` check (the house material actually changed).
// 2. 1 extra animal of the species kept in each stabled pasture — the new
//    tail variant `CardEffect::AfterRenovationGainPerStabledPasture`, fired
//    from the same scan. The extra animal is placed in the same stabled
//    pasture it duplicates (the species is unchanged, so the mixed-pasture
//    rule never triggers) and is bounded by that pasture's live capacity —
//    the deterministic automatic animal-gain convention shared with A083's
//    after-fence sheep placement and the pig-market overflow discard. A
//    stabled pasture without animals grants nothing (nothing is kept there),
//    and unfenced stables are not pastures.
//
// The ledger marks B168 eligible at 4 players only
// (`eligible_2=no, eligible_3=no, eligible_4=yes`, Consul Dirigens deck), so
// the card joins the 4-player deal pool exclusively.
// Spec: data/bga-card-specs/B168.json. Test contract:
// data/bga-card-tests/B168.json (B168-normal / B168-zero-stabled-pastures).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for B168 牧畜の達人 (Pasture Master).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B168".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            // 「改築するたびに、食料2を得る。」
            CardEffect::AfterRenovationGain {
                good: Good::Food,
                amount: 2,
            },
            // 「さらに、厩のある牧場1つにつき、そこで飼っている家畜を1頭ずつ
            // 追加で得る。」
            CardEffect::AfterRenovationGainPerStabledPasture {
                animals_per_pasture: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_events::dispatch_after_clay_construction;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, play, verified_band_a_cards,
        verified_band_b_cards, CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{pasture_border, Animal, Config, Game, Good, House, Pasture, Player, Tile};
    use std::collections::{BTreeMap, BTreeSet};

    const ID: &str = "B168";

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B168.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B168.json"
    ));

    fn set_with_card() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    /// A player with B168 in the played area, a Wood house and the given
    /// pastures. `cells` entries are (cell index, animal, quantity, stable).
    fn player_with_card(pastures: &[(usize, Animal, u32, bool)]) -> Player {
        let mut player = Player::new(0, 0);
        player.played_cards.push(ID.to_owned());
        for (index, &(cell, animal, quantity, stable)) in pastures.iter().enumerate() {
            let id = index as u8;
            player.farm[cell].tile = Tile::Pasture { id };
            player.farm[cell].stable = stable;
            player
                .fences
                .extend(pasture_border(&[cell]).iter().copied());
            player.pastures.push(Pasture {
                id,
                cells: vec![cell],
                animal: Some(animal),
                quantity,
            });
        }
        player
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
        let mut cards = crate::cards::CardState::default();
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
        assert!(pending.is_none(), "the B168 grant never pauses");
        players
    }

    fn pasture_of(player: &Player, id: u8) -> &Pasture {
        player
            .pastures
            .iter()
            .find(|pasture| pasture.id == id)
            .expect("the pasture exists")
    }

    #[test]
    fn b168_definition_matches_the_printed_card_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, ID);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::AfterRenovationGain {
                    good: Good::Food,
                    amount: 2,
                },
                CardEffect::AfterRenovationGainPerStabledPasture {
                    animals_per_pasture: 1,
                },
            ]
        );
        assert_eq!(definition.effects[0].public_tag(), "after_renovation_gain");
        assert_eq!(
            definition.effects[1].public_tag(),
            "after_renovation_gain_per_stabled_pasture"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B168 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "牧畜の達人");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["effects"][0]["trigger"], "renovate");
        assert_eq!(
            spec["effects"][0]["steps"][0]["params"],
            serde_json::json!({ "good": "food", "amount": 2 })
        );
        assert_eq!(
            spec["effects"][0]["steps"][1]["params"],
            serde_json::json!({
                "kind": "gain_animals_in_stabled_pastures",
                "animals_per_stabled_pasture": 1
            })
        );
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("B168 contract JSON");
        let cases: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(cases, vec!["B168-normal", "B168-zero-stabled-pastures"]);
        // B168-normal: renovating with 2 stabled pastures gains food 2 and
        // 2 animals (1 per stabled pasture).
        assert_eq!(
            contract["cases"][0]["expected"],
            serde_json::json!({ "food_delta": 2, "animals_delta": 2 })
        );
        // B168-zero-stabled-pastures: the food half still pays.
        assert_eq!(
            contract["cases"][1]["expected"],
            serde_json::json!({ "food_delta": 2, "animals_delta": 0 })
        );
    }

    #[test]
    fn b168_is_collected_exactly_once_and_dealt_only_at_four_players() {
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
            .expect("B168 must stay catalogued in the default registry");
        assert_eq!(
            card.to_card_definition(),
            card_definition(),
            "registry projection keeps the printed definition"
        );
        // The ledger marks B168 eligible at 4 players only.
        assert!(
            card_set_for_game(2, true).definition(ID).is_none(),
            "B168 is not dealt at 2 players"
        );
        assert!(
            card_set_for_game(3, true).definition(ID).is_none(),
            "B168 is not dealt at 3 players"
        );
        assert!(
            card_set_for_game(4, true).definition(ID).is_some(),
            "B168 is dealt at 4 players"
        );

        // The printed play is an uncosted occupation: the legacy play path
        // moves the card into the played area without paying anything.
        let set = set_with_card();
        let def = set.definition(ID).expect("B168 in the set");
        let mut player = Player::new(0, 0);
        assert!(can_play(&set, def, &player, 1, 0));
        let mut hand = vec![ID.to_owned()];
        play(&set, &mut hand, &mut player, ID, CardKind::Occupation, 1, 0)
            .expect("the legacy play must succeed");
        assert!(player.played_cards.iter().any(|id| id == ID));
        assert!(hand.is_empty());
    }

    /// Contract `B168-normal`: renovating with two stabled pastures (sheep
    /// and boar) gains food 2 plus 1 extra sheep and 1 extra boar, each into
    /// the pasture it duplicates. An unstabled pasture is never counted.
    #[test]
    fn b168_normal_gains_food_and_animals_per_stabled_pasture() {
        let set = set_with_card();
        // Cell 14: stabled sheep pasture (2 sheep, capacity 4).
        // Cell 13: stabled boar pasture (1 boar, capacity 4).
        // Cell 12: unstabled cattle pasture (2 cattle, capacity 2).
        let owner = player_with_card(&[
            (14, Animal::Sheep, 2, true),
            (13, Animal::Boar, 1, true),
            (12, Animal::Cattle, 2, false),
        ]);
        let food_before = owner.supply.get(Good::Food);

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
        assert_eq!(
            renovated.supply.get(Good::Food),
            food_before + 2,
            "the printed food 2 is gained"
        );
        assert_eq!(pasture_of(renovated, 0).quantity, 3, "1 extra sheep");
        assert_eq!(pasture_of(renovated, 0).animal, Some(Animal::Sheep));
        assert_eq!(pasture_of(renovated, 1).quantity, 2, "1 extra boar");
        assert_eq!(pasture_of(renovated, 1).animal, Some(Animal::Boar));
        assert_eq!(
            pasture_of(renovated, 2).quantity,
            2,
            "the unstabled pasture is never counted"
        );
    }

    /// Contract `B168-zero-stabled-pastures`: with no stabled pasture the
    /// owner still gains the food 2, and no animal moves.
    #[test]
    fn b168_zero_stabled_pastures_gains_only_food() {
        let set = set_with_card();
        // Only unstabled pastures (and no pasture at all on the second seat).
        let owner = player_with_card(&[(14, Animal::Sheep, 2, false)]);
        let food_before = owner.supply.get(Good::Food);

        let players = dispatch_renovation_for(
            &set,
            0,
            &owner,
            House::Clay,
            3,
            vec![owner.clone(), Player::new(1, 0)],
        );
        let renovated = &players[0];
        assert_eq!(
            renovated.supply.get(Good::Food),
            food_before + 2,
            "the food half pays without stabled pastures"
        );
        assert_eq!(pasture_of(renovated, 0).quantity, 2, "no animal moves");

        // A player without any pasture gains only the food.
        let bare = player_with_card(&[]);
        let bare_food = bare.supply.get(Good::Food);
        let players = dispatch_renovation_for(
            &set,
            0,
            &bare,
            House::Clay,
            3,
            vec![bare.clone(), Player::new(1, 0)],
        );
        assert_eq!(players[0].supply.get(Good::Food), bare_food + 2);
        assert!(players[0].pastures.is_empty());
    }

    /// Room work without a material change and another seat's renovation
    /// grant nothing; the grant fires on every renovation of the owner.
    #[test]
    fn b168_non_renovations_and_other_seats_grant_nothing() {
        let set = set_with_card();
        let owner = player_with_card(&[(14, Animal::Sheep, 2, true)]);
        let food_before = owner.supply.get(Good::Food);

        // Adding rooms without changing the material is not a renovation.
        let players = dispatch_renovation_for(
            &set,
            0,
            &owner,
            House::Wood,
            3,
            vec![owner.clone(), Player::new(1, 0)],
        );
        assert_eq!(players[0].supply.get(Good::Food), food_before);
        assert_eq!(pasture_of(&players[0], 0).quantity, 2);

        // Another seat's renovation does not pay the owner.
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
        assert_eq!(players[0].supply.get(Good::Food), food_before);
        assert_eq!(pasture_of(&players[0], 0).quantity, 2);

        // The owner's second renovation (clay -> stone) pays again.
        let mut mid = owner.clone();
        mid.house = House::Clay;
        let mid_food = mid.supply.get(Good::Food);
        let players = dispatch_renovation_for(
            &set,
            0,
            &mid,
            House::Stone,
            5,
            vec![mid.clone(), Player::new(1, 0)],
        );
        assert_eq!(players[0].supply.get(Good::Food), mid_food + 2);
        assert_eq!(pasture_of(&players[0], 0).quantity, 3);
    }

    /// The grant is bounded by the pasture's live capacity, and a stabled
    /// pasture without animals grants nothing (nothing is kept there).
    #[test]
    fn b168_capacity_clamp_and_empty_stabled_pasture() {
        let set = set_with_card();

        // A full stabled pasture (4/4 on one stable cell) grants nothing.
        let full = player_with_card(&[(14, Animal::Sheep, 4, true)]);
        let players = dispatch_renovation_for(
            &set,
            0,
            &full,
            House::Clay,
            3,
            vec![full.clone(), Player::new(1, 0)],
        );
        assert_eq!(pasture_of(&players[0], 0).quantity, 4, "capacity clamp");

        // A stabled pasture with room left takes exactly the extra animal.
        let partial = player_with_card(&[(14, Animal::Sheep, 3, true)]);
        let players = dispatch_renovation_for(
            &set,
            0,
            &partial,
            House::Clay,
            3,
            vec![partial.clone(), Player::new(1, 0)],
        );
        assert_eq!(pasture_of(&players[0], 0).quantity, 4);

        // A stabled but empty pasture grants nothing: no animal is kept
        // there to duplicate.
        let mut empty = player_with_card(&[]);
        empty.farm[14].tile = Tile::Pasture { id: 0 };
        empty.farm[14].stable = true;
        empty.fences.extend(pasture_border(&[14]).iter().copied());
        empty.pastures.push(Pasture {
            id: 0,
            cells: vec![14],
            animal: None,
            quantity: 0,
        });
        let players = dispatch_renovation_for(
            &set,
            0,
            &empty,
            House::Clay,
            3,
            vec![empty.clone(), Player::new(1, 0)],
        );
        assert_eq!(pasture_of(&players[0], 0).quantity, 0);
        assert_eq!(pasture_of(&players[0], 0).animal, None);
    }

    /// Live path: with B168 in front of seat 0 and a stabled sheep pasture,
    /// the owner's HouseRedevelopment renovation pays the printed food 2 and
    /// places the extra sheep, while the renovation payment itself runs.
    #[test]
    fn b168_live_renovation_gains_food_and_livestock() {
        let mut set = crate::cards::verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 168,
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

        // Reveal through round 11 (HouseRedevelopment included) while keeping
        // the revealed/hidden partition exact, as in the B076 fixture.
        let mut revealed = game.public.revealed.clone();
        for round_card in crate::model::RoundCard::ALL {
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

        // A stabled sheep pasture on cell 14 (2 sheep, capacity 4).
        let owner = &mut game.public.players[0];
        owner.farm[14].tile = Tile::Pasture { id: 0 };
        owner.farm[14].stable = true;
        owner.fences = pasture_border(&[14]);
        owner.pastures.push(Pasture {
            id: 0,
            cells: vec![14],
            animal: Some(Animal::Sheep),
            quantity: 2,
        });
        let food_before = owner.supply.get(Good::Food);

        game.public.workers_placed[0] = 0;
        game.public.players[0].supply.clay = 2;
        game.public.players[0].supply.reed = 1;
        game.public.active_player = 0;
        game.apply(Action {
            space: crate::model::Space::HouseRedevelopment,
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
        assert_eq!(
            owner.supply.get(Good::Food),
            food_before + 2,
            "the printed food 2 is gained"
        );
        assert_eq!(
            pasture_of(owner, 0).quantity,
            3,
            "the extra sheep joins its stabled pasture"
        );
        assert!(game.pending().is_none());
        game.validate()
            .expect("state stays valid after the renovation");
    }
}
