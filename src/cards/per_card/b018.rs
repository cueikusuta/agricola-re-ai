// B018 草地鍬 (Grassland Harrow) - per-card definition (Issue #2794).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination, RoundSpaceTargets,
};
use crate::model::{Good, RoundSpacePayload};

/// Returns the CardDefinition for B018 草地鍬 (Grassland Harrow).
///
/// Consul Dirigens minor improvement, cost 2 wood, 0 printed points,
/// prerequisite 「職業2とストックに建設資材1」. On play, add the number of
/// building materials in stock (wood + clay + reed + stone, the D022 労働許可証
/// reading recorded in docs/rule-decisions.md) to the current round and place
/// 1 field tile on that round space; at the start of that round the field is
/// plowed. The round-start half keeps the action-less B020 鎖状農具
/// auto-placement shape: the spec (data/bga-card-specs/B018.json) records
/// `optional: false` / `decision_owner: none` for it, and the printed
/// 「耕せる」 is permissive, so a farm without a legal cell simply plows
/// nothing. Sources: ledger card_text (data/bga-card-base-ledger.csv) and
/// agricola.cloudfree.jp ?p=3239, which agree on the printed text; the spec
/// JSON omits the printed prerequisite, so it is implemented here from the
/// ledger prerequisite column + the BGA wiki page.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B018".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 2)],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(2),
            },
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumBuildingMaterials(1),
            },
            CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::ConstructionMaterialsInStock,
                payloads: vec![RoundSpacePayload::FieldTile],
                action: None,
                from_supply: false,
            },
            CardEffect::StartRoundCollectOwnRoundSpace,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        can_play, card_set_for_game, prerequisites_met, CardEffect, CardKind, CardRequirement,
        RoundSpaceTargets,
    };
    use crate::engine::{place_auto_fields, Action, Detail};
    use crate::model::{Config, Game, Good, RoundSpacePayload, Space, Tile};

    /// Seat 0 holds B018; the remaining minors/occupations fill the two hands
    /// (the a019_handplow_tests harness shape).
    fn b018_game(seed: u64) -> Game {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition("B018").is_some(),
            "B018 joins the pool through the per-card collection"
        );
        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "B018")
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
        hands[0].push("B018".to_owned());
        hands[0].extend(minors.iter().take(6).cloned());
        hands[0].extend(occupations.iter().take(7).cloned());
        hands[1].extend(minors.iter().skip(6).take(7).cloned());
        hands[1].extend(occupations.iter().skip(7).take(7).cloned());
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .expect("game setup")
    }

    /// Two occupations of the set that no hand holds, moved in front of
    /// seat 0 (the a071 hand-surgery pattern) so the printed 「職業2」
    /// prerequisite is satisfiable without playing them for real.
    fn grant_two_occupations(game: &mut Game, count: usize) -> Vec<String> {
        let mut in_hand: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for hand in &game.cards.hands {
            in_hand.extend(hand.iter().cloned());
        }
        let picked: Vec<String> = game
            .cards
            .undealt
            .iter()
            .filter(|id| {
                game.card_set
                    .definition(id)
                    .is_some_and(|card| card.kind == CardKind::Occupation)
            })
            .filter(|id| !in_hand.contains(*id))
            .take(count)
            .cloned()
            .collect();
        for id in &picked {
            game.cards.undealt.retain(|other| other != id);
            game.public.players[0].played_cards.push(id.clone());
        }
        assert_eq!(picked.len(), count, "two spare occupations must exist");
        picked
    }

    /// Seat-aware neutral filler. Seat 0 only takes the three permanent
    /// non-accumulation spaces (food/grain), so its building-material stock
    /// never changes before the printed play; seat 1 absorbs the board's
    /// accumulation stock instead. TravelingPlayers is 4-player only and
    /// MeetingPlace is single-use, so neither belongs in the list.
    fn fill_one(game: &mut Game) {
        let seat = game.public.active_player;
        let legal = game.legal_spaces();
        let preferred: &[Space] = if seat == 0 {
            &[Space::DayLaborer, Space::Fishing, Space::GrainSeeds]
        } else {
            &[
                Space::Forest,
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

    fn play_b018(game: &mut Game) -> Result<(), String> {
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "B018".into(),
            },
        })
        .map(|_| ())
    }

    /// Spec case B018-normal: played in round 3 with 2 building materials in
    /// stock, the field tile is marked on round space 3 + 2 = 5 and the
    /// printed 2-wood cost is paid.
    #[test]
    fn b018_normal_marks_the_building_material_round() {
        let mut game = b018_game(18);
        grant_two_occupations(&mut game, 2);
        advance(&mut game, 3);
        game.public.players[0].supply.set(Good::Wood, 2);
        play_b018(&mut game).expect("B018 play succeeds");

        let player = &game.public.players[0];
        assert_eq!(player.supply.get(Good::Wood), 0, "printed cost paid");
        let deliveries = &player.round_space_deliveries;
        assert_eq!(
            deliveries.keys().copied().collect::<Vec<_>>(),
            [5],
            "round 3 + 2 building materials marks round 5"
        );
        let entry = &deliveries[&5][0];
        assert_eq!(entry.card_id, "B018");
        assert_eq!(entry.payload, RoundSpacePayload::FieldTile);
        assert_eq!(entry.action, None, "auto-placement shape, like B020");
    }

    /// Spec case B018-round: at the start of the marked round the field tile
    /// is plowed onto the farm (deterministic first legal cell) and the
    /// marker is consumed exactly once.
    #[test]
    fn b018_round_start_plows_the_marked_field() {
        let mut game = b018_game(18);
        grant_two_occupations(&mut game, 2);
        advance(&mut game, 3);
        game.public.players[0].supply.set(Good::Wood, 2);
        play_b018(&mut game).expect("B018 play succeeds");

        let expected_cell = {
            let mut preview = game.public.players[0].clone();
            place_auto_fields(&mut preview, 1, true)
                .expect("auto planning never errors")
                .remove(0)
        };
        advance(&mut game, 5);
        let player = &game.public.players[0];
        assert_eq!(player.fields(), 1, "fields delta at the marked round");
        assert!(
            matches!(
                player.farm[expected_cell].tile,
                Tile::Field { crop: None, .. }
            ),
            "the default plows the first legal cell {expected_cell}"
        );
        assert!(
            player.round_space_deliveries.is_empty(),
            "the marker is consumed at its round"
        );
    }

    /// The printed 「職業2」 prerequisite: with only one occupation in front
    /// the play is rejected and nothing changes.
    #[test]
    fn b018_requires_two_occupations() {
        let mut game = b018_game(18);
        grant_two_occupations(&mut game, 1);
        advance(&mut game, 3);
        game.public.players[0].supply.set(Good::Wood, 2);
        assert!(
            play_b018(&mut game).is_err(),
            "one played occupation must not satisfy 職業2"
        );
        let player = &game.public.players[0];
        assert_eq!(player.supply.get(Good::Wood), 2, "cost untouched");
        assert!(player.round_space_deliveries.is_empty());
    }

    /// The printed 「ストックに建設資材1」 prerequisite follows the D022
    /// 労働許可証 reading: a combined wood/clay/reed/stone stock count of at
    /// least 1, judged before the printed cost is paid. The two synthetic
    /// occupations (the d040_prerequisites harness shape) isolate the halves:
    /// 職業2 is satisfied by construction here.
    #[test]
    fn b018_building_material_prerequisite_follows_the_d022_reading() {
        let mut set = card_set_for_game(2, true);
        for id in ["OCC1", "OCC2"] {
            set.definitions.push(crate::cards::CardDefinition {
                use_limit: None,
                id: id.to_owned(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
        }
        let def = set.definition("B018").expect("registered").clone();
        let mut player = crate::model::Player::new(0, 3);
        player.played_cards.push("OCC1".into());
        player.played_cards.push("OCC2".into());

        assert!(
            !prerequisites_met(&set, &def, &player, 3),
            "no building material in stock fails the material half"
        );
        player.supply.set(Good::Clay, 1);
        assert!(
            prerequisites_met(&set, &def, &player, 3),
            "clay alone satisfies the combined reading"
        );
        assert!(
            !can_play(&set, &def, &player, 3, 0),
            "the printed 2-wood cost still gates the play"
        );
        player.supply.set(Good::Clay, 0);
        player.supply.set(Good::Wood, 2);
        assert!(prerequisites_met(&set, &def, &player, 3));
        assert!(can_play(&set, &def, &player, 3, 0));
    }

    /// The target round is the D022 shape `current + building materials`,
    /// dropped entirely when it lands past round 14 (nothing is stored for a
    /// round that never starts).
    #[test]
    fn b018_targets_current_round_plus_building_materials() {
        // The definition declares the prerequisite halves before the
        // placement effect, so scan for the placement instead of assuming
        // it is the first effect.
        let targets = card_definition()
            .effects
            .iter()
            .find_map(|effect| match effect {
                CardEffect::OnPlayPlaceOnRoundSpaces { targets, .. } => Some(targets.clone()),
                _ => None,
            })
            .expect("B018 must declare the round-space placement");
        assert!(matches!(
            targets,
            RoundSpaceTargets::ConstructionMaterialsInStock
        ));

        let mut player = crate::model::Player::new(0, 3);
        player.supply.set(Good::Wood, 2);
        assert_eq!(targets.resolve(3, &player), vec![Some(5)]);
        player.supply.set(Good::Reed, 1);
        assert_eq!(targets.resolve(3, &player), vec![Some(6)]);
        player.supply.set(Good::Stone, 10);
        assert_eq!(
            targets.resolve(13, &player),
            vec![None],
            "past round 14 nothing is marked"
        );
        assert_eq!(
            targets.resolve(14, &player),
            vec![None],
            "no offset can leave a marker in a finished game"
        );
    }

    /// The definition keeps the printed cost/points and the two-halves
    /// vocabulary (placement + round-start collection).
    #[test]
    fn b018_definition_shape_matches_the_printed_card() {
        let def = card_definition();
        assert_eq!(def.id, "B018");
        assert_eq!(def.kind, CardKind::MinorImprovement);
        assert_eq!(def.cost, vec![(Good::Wood, 2)]);
        assert_eq!(def.points, 0);
        let mut requirements = def.effects.iter().filter_map(|effect| match effect {
            CardEffect::Prerequisite { rule } => Some(rule),
            _ => None,
        });
        assert!(matches!(
            requirements.next(),
            Some(CardRequirement::MinimumOccupations(2))
        ));
        assert!(matches!(
            requirements.next(),
            Some(CardRequirement::MinimumBuildingMaterials(1))
        ));
        assert!(requirements.next().is_none(), "no other prerequisites");
        assert!(matches!(
            def.effects.last(),
            Some(CardEffect::StartRoundCollectOwnRoundSpace)
        ));
    }
}
