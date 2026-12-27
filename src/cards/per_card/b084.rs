// B084 どんぐりいっぱいのカゴ (Acorns Basket) - per-card definition (Issue #3198).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source): これ以降の2ラウンドのスペースに猪を1頭ずつ置く。これらのラウンドの
// はじめにその猪を得る。 ("Place 1 boar on each of the next 2 round spaces;
// gain that boar at the start of each of those rounds.")
//
// Cost: 1 reed (ledger cost `reed:1`, spec play.cost), prerequisite 職業3
// (ledger prerequisite column, spec prerequisites occupation_count min 3),
// 0 printed points. `post_play.destination` is `played_area` (Issue #715:
// only the per-deck cards 001-009 pass left, so this card stays in front of
// its owner).
//
// The whole effect uses existing vocabulary, so no new CardEffect variant or
// dispatcher change is needed: `OnPlayPlaceOnRoundSpaces` with
// `RoundSpaceTargets::NextN(2)` resolves the two rounds strictly after the
// play round (dropping anything past round 14, so a round-13 play marks only
// round 14 and a round-14 play marks nothing), exactly the printed
// 「これ以降の2ラウンド」. One boar payload is repeated on every surviving
// target, and `StartRoundCollectOwnRoundSpace` pays each marker to the owner
// at that round's start through the shared B041 ハウベルグ animal-collection
// arm (`collect_round_deliveries` -> `auto_animal_plan` +
// `engine::place_animals`). `from_supply: false` keeps the placed boars new
// material (the card asks to place boars, not to pay them from stock).
// Spec: data/bga-card-specs/B084.json (`gain_resource` with
// `schedule: boar 1 rounds_ahead [1, 2]`, `bga_checked`, no unresolved
// fields). Test contract: data/bga-card-tests/B084.json (B084-normal /
// B084-prereq-fail).
//
// Registered through build.rs's per-card collector: `verified_band_a_cards`
// appends `all_per_card_definitions()`, so B084 joins the default registry
// pool without touching any band file.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination, RoundSpaceTargets,
};
use crate::model::{Animal, Good, RoundSpacePayload};

/// Returns the CardDefinition for B084 どんぐりいっぱいのカゴ (Acorns Basket).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B084".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Reed, 1)],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(3),
            },
            CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::NextN(2),
                action: None,
                from_supply: false,
                payloads: vec![RoundSpacePayload::Animal {
                    animal: Animal::Boar,
                    amount: 1,
                }],
            },
            CardEffect::StartRoundCollectOwnRoundSpace,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use crate::card_events::{dispatch_play, dispatch_start_round};
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, prerequisites_met,
        verified_band_a_cards, CardDefinition, CardEffect, CardKind, CardRequirement, CardSet,
        CardState, PostPlayDestination, RoundSpaceTargets,
    };
    use crate::model::{Animal, Good, Pasture, Player, RoundSpacePayload};
    use crate::registry::{build_default_registry, EventKind};

    use super::card_definition;

    const ID: &str = "B084";

    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B084.json"
    ));

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B084.json"
    ));

    /// The shared band-A pool: build.rs auto-collection wires every per-card
    /// file into `all_per_card_definitions()`, which `verified_band_a_cards`
    /// appends, so every test below plays B084 from the pool it is dealt from.
    fn b084_set() -> CardSet {
        CardSet {
            definitions: verified_band_a_cards(),
        }
    }

    /// Three synthetic occupations (the d040_prerequisites harness shape) so
    /// the printed 職業3 prerequisite is satisfiable without playing them for
    /// real: `occupation_count` counts played cards whose set definition is
    /// an occupation, so nothing else about them matters.
    fn set_with_three_occupations() -> CardSet {
        let mut set = b084_set();
        for id in ["OCC1", "OCC2", "OCC3"] {
            set.definitions.push(CardDefinition {
                use_limit: None,
                id: id.to_owned(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            });
        }
        set
    }

    /// A player with the three synthetic occupations in front and a
    /// two-cell pasture (capacity 4) that deterministically houses both
    /// collected boars.
    fn owner_with_three_occupations(set: &CardSet) -> Player {
        let mut p = Player::new(0, 0);
        p.supply.reed = 1;
        for id in ["OCC1", "OCC2", "OCC3"] {
            assert!(
                set.definition(id).is_some(),
                "synthetic occupation {id} must be defined"
            );
            p.played_cards.push(id.to_owned());
        }
        p.pastures.push(Pasture {
            id: 0,
            cells: vec![0, 1],
            animal: None,
            quantity: 0,
        });
        p
    }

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

    fn boar(amount: u32) -> RoundSpacePayload {
        RoundSpacePayload::Animal {
            animal: Animal::Boar,
            amount,
        }
    }

    /// Definition parity with the printed card and the spec/test contract:
    /// minor improvement, 1 reed cost, 0 printed points, 職業3 prerequisite,
    /// one boar on each of the next two round spaces, round-start collection,
    /// and played_area post-play destination.
    #[test]
    fn b084_definition_matches_the_printed_card() {
        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("B084 contract JSON");
        assert_eq!(contract["card_id"], ID);
        assert_eq!(contract["cases"][0]["id"], "B084-normal");
        assert_eq!(contract["cases"][1]["id"], "B084-prereq-fail");

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B084 spec JSON");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{"good": "reed", "amount": 1}])
        );
        assert_eq!(
            spec["play"]["prerequisites"],
            serde_json::json!([{"predicate": "occupation_count", "params": {"min": 3}}])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "on_play");
        assert_eq!(
            effect["steps"][0]["params"]["schedule"],
            serde_json::json!({"resource": "boar", "amount": 1, "rounds_ahead": [1, 2]})
        );
        assert_eq!(effect["optional"], false);
        assert_eq!(effect["frequency"], "once");

        let card = card_definition();
        assert_eq!(card.id, ID);
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Reed, 1)]);
        assert_eq!(card.points, 0);
        assert_eq!(card.use_limit, None);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            card.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(3),
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: RoundSpaceTargets::NextN(2),
                    action: None,
                    from_supply: false,
                    payloads: vec![boar(1)],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ]
        );
    }

    /// The per-card wiring: build.rs collects this file exactly once into
    /// `all_per_card_definitions()`, which `verified_band_a_cards` appends so
    /// B084 is dealt in registry games (no band file edit needed), and the
    /// default registry indexes both its play and round-start events.
    #[test]
    fn b084_is_collected_by_the_generated_per_card_registration() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == ID)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());
        assert!(
            verified_band_a_cards().iter().any(|card| card.id == ID),
            "B084 must be collected into verified_band_a_cards"
        );
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true)
                    .definition(ID)
                    .is_some(),
                "B084 must be dealt at {players} players"
            );
        }

        let registry = build_default_registry().expect("default registry must build");
        let card_id = registry
            .card_id(ID)
            .expect("B084 must be registered in the default registry");
        let card = registry
            .get_by_external(ID)
            .expect("B084 must stay catalogued in the default registry");
        assert_eq!(card.to_card_definition(), card_definition());
        assert!(registry
            .event_candidates(EventKind::CardPlayed)
            .contains(&card_id));
        assert!(registry
            .event_candidates(EventKind::RoundStart)
            .contains(&card_id));
    }

    /// `B084-normal`: played in round 3 with an empty boar stock (the
    /// contract setup), the card places 1 boar on the next two round spaces
    /// (rounds 4 and 5, no marker on any other round), and each marker pays
    /// 1 boar to the owner at that round's start. The placed boars are new
    /// material, not paid from stock; only the printed 1 reed cost is paid.
    #[test]
    fn b084_normal_places_a_boar_on_each_of_the_next_two_rounds() {
        let set = set_with_three_occupations();
        let mut p = owner_with_three_occupations(&set);
        assert_eq!(p.animal_count(Animal::Boar), 0, "contract setup: 0 boars");
        play_card_in_round(&set, &mut p, ID, 3).unwrap();

        assert_eq!(p.supply.reed, 0, "the printed 1 reed cost is paid");
        let marked: Vec<u8> = p.round_space_deliveries.keys().copied().collect();
        assert_eq!(marked, vec![4, 5], "the next two rounds are marked");
        for round in [4_u8, 5] {
            assert_eq!(p.round_space_deliveries[&round][0].payload, boar(1));
            assert_eq!(
                p.round_space_deliveries[&round][0].card_id, ID,
                "the marker names its own card"
            );
        }
        assert_eq!(
            p.animal_count(Animal::Boar),
            0,
            "placed boars stay on the round spaces until their round starts"
        );

        for round in [4_u8, 5] {
            let before = p.animal_count(Animal::Boar);
            collect_round(&set, &mut p, round);
            assert_eq!(
                p.animal_count(Animal::Boar),
                before + 1,
                "round {round} start pays exactly its own boar"
            );
        }
        assert_eq!(p.supply.reed, 0, "boars are never paid from the reed stock");
        assert!(p.round_space_deliveries.is_empty());
        // A later round without a marker grants nothing.
        collect_round(&set, &mut p, 6);
        assert_eq!(p.animal_count(Animal::Boar), 2, "no marker on round 6");
    }

    /// Only the two rounds strictly after the play round receive a boar:
    /// played in round 2 -> rounds 3/4; played in round 13 -> round 14 only
    /// (round 15 does not exist); played in round 14 (or later) -> nothing,
    /// because no printed future round remains.
    #[test]
    fn b084_late_play_marks_only_future_rounds() {
        let set = set_with_three_occupations();

        let mut p2 = owner_with_three_occupations(&set);
        play_card_in_round(&set, &mut p2, ID, 2).unwrap();
        assert_eq!(
            p2.round_space_deliveries.keys().copied().collect::<Vec<_>>(),
            vec![3, 4],
            "round 2 itself has already started"
        );
        collect_round(&set, &mut p2, 3);
        collect_round(&set, &mut p2, 4);
        assert_eq!(p2.animal_count(Animal::Boar), 2);

        let mut p13 = owner_with_three_occupations(&set);
        play_card_in_round(&set, &mut p13, ID, 13).unwrap();
        assert_eq!(
            p13
                .round_space_deliveries
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            vec![14],
            "only round 14 is still future in a round-13 play"
        );
        collect_round(&set, &mut p13, 14);
        assert_eq!(p13.animal_count(Animal::Boar), 1);
        assert!(p13.round_space_deliveries.is_empty());

        let mut p14 = owner_with_three_occupations(&set);
        play_card_in_round(&set, &mut p14, ID, 14).unwrap();
        assert!(
            p14.round_space_deliveries.is_empty(),
            "no still-unstarted round remains"
        );
        collect_round(&set, &mut p14, 14);
        assert_eq!(p14.animal_count(Animal::Boar), 0);
    }

    /// `B084-prereq-fail`: the printed 職業3 prerequisite gates the play.
    /// With 0-2 occupations the play is rejected (and nothing changes);
    /// 3 occupations satisfy it. The 1-reed cost is judged separately and
    /// other resources never substitute for the reed.
    #[test]
    fn b084_requires_three_occupations() {
        let set = set_with_three_occupations();
        let card = set.definition(ID).expect("B084 in the band-A pool");

        // Boardless legality: 0..=2 occupations fail, 3 satisfies.
        for played in 0..=2usize {
            let mut p = Player::new(0, 0);
            p.supply.reed = 1;
            for id in set
                .definitions
                .iter()
                .filter(|def| def.kind == CardKind::Occupation && def.id.starts_with("OCC"))
                .take(played)
                .map(|def| def.id.clone())
            {
                p.played_cards.push(id);
            }
            assert!(
                !can_play(&set, card, &p, 3, 0),
                "{played} occupation(s) must not satisfy 職業3"
            );
            assert!(
                !prerequisites_met(&set, card, &p, 3),
                "the prerequisite itself must fail at {played} occupation(s)"
            );
        }
        let full = owner_with_three_occupations(&set);
        assert!(can_play(&set, card, &full, 3, 0), "3 occupations satisfy 職業3");

        // The harness refuses the illegal play and leaves no marker behind.
        let mut short = owner_with_three_occupations(&set);
        short.played_cards.pop();
        short.supply.reed = 1;
        assert_eq!(short.played_cards.len(), 2, "two occupations in front");
        assert!(
            play_card_in_round(&set, &mut short, ID, 3).is_err(),
            "2 occupations cannot play B084"
        );
        assert_eq!(
            short.supply.reed, 1,
            "an illegal play never pays the printed cost"
        );
        assert!(short.round_space_deliveries.is_empty());

        // The reed cost is separate from the prerequisite: 3 occupations but
        // no reed still cannot play, and other resources never substitute.
        let mut reedless = owner_with_three_occupations(&set);
        reedless.supply.reed = 0;
        assert!(!can_play(&set, card, &reedless, 3, 0), "0 reed cannot pay");
        reedless.supply.wood = 99;
        reedless.supply.clay = 99;
        reedless.supply.food = 99;
        reedless.supply.stone = 99;
        assert!(
            !can_play(&set, card, &reedless, 3, 0),
            "other resources never substitute for the reed"
        );
    }
}
