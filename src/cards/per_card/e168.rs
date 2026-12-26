// E168 Apprentice Animal Trainer - per-card definition (Issue #3366).
// Plain line comments only: this file is pulled in via include! inside a
// generated mod block, where inner doc comments fail with E0753.
//
// Occupation, no cost, 0 printed points, no prerequisite, stays in the
// played area (ledger row E168 card_text; data/bga-card-specs/E168.json).
//
// Printed meaning (paraphrased): at the start of each round, for each
// unoccupied wood/clay/stone room gain 1 sheep/boar/cattle respectively.
// Unoccupied rooms are rooms minus family members; the house material
// (Player::house) picks the animal, so the three gains collapse into
// one count-scaled round-start effect
// (CardEffect::StartRoundGainAnimalPerUnoccupiedRoomByHouse).
//
// Scope note: only physical room tiles on the farm board are counted
// (Player::rooms), matching the "in your house" reading recorded in
// docs/rule-decisions.md (2026-12-14 section 4): card-as-room slots
// (e.g. E052) are not counted. Gained animals follow the standard
// placement rules (pasture, stable, pet, then discard) with no player
// decision at round start; see the handler in
// src/card_events/round.rs.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Animal;

/// Returns the CardDefinition for E168 Apprentice Animal Trainer.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E168".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::StartRoundGainAnimalPerUnoccupiedRoomByHouse {
            wood_animal: Animal::Sheep,
            clay_animal: Animal::Boar,
            stone_animal: Animal::Cattle,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardEffect, CardKind, PostPlayDestination,
    };
    use crate::model::{Animal, Config, Game, House, Pasture, Tile};

    const CARD: &str = "E168";

    /// Build a player with `rooms` physical room tiles, the given family
    /// size and house material, plus one empty two-cell pasture so gained
    /// animals have a legal home and the counts are observable.
    fn setup(housel: House, family: u8, rooms: usize) -> (Game, usize) {
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 3366,
                additional_action_space_enabled: false,
            },
            card_set_for_game(2, true),
        )
        .expect("E168 scenario setup");
        let owner = 0usize;
        let p = &mut game.public.players[owner];
        p.house = housel;
        p.family = family;
        let mut placed = p.rooms();
        for cell in p.farm.iter_mut() {
            if placed >= rooms {
                break;
            }
            if matches!(cell.tile, Tile::Empty) {
                cell.tile = Tile::Room;
                placed += 1;
            }
        }
        assert_eq!(
            p.rooms(),
            rooms,
            "setup must leave exactly the requested room count"
        );
        // One empty 2-cell pasture (capacity 4) on the last farm cells.
        let cells: Vec<usize> = (0..p.farm.len())
            .rev()
            .filter(|&i| matches!(p.farm[i].tile, Tile::Empty))
            .take(2)
            .collect();
        assert_eq!(cells.len(), 2, "setup needs two empty farm cells");
        for &i in &cells {
            p.farm[i].tile = Tile::Pasture { id: 0 };
        }
        p.pastures.push(Pasture {
            id: 0,
            cells: cells.clone(),
            animal: None,
            quantity: 0,
        });
        p.played_cards.push(CARD.to_owned());
        (game, owner)
    }

    #[test]
    fn e168_definition_matches_the_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "E168 has no play cost");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::StartRoundGainAnimalPerUnoccupiedRoomByHouse {
                wood_animal: Animal::Sheep,
                clay_animal: Animal::Boar,
                stone_animal: Animal::Cattle,
            }],
            "one round-start gain per unoccupied room"
        );
    }

    #[test]
    fn e168_joins_the_game_card_set() {
        let collected = all_per_card_definitions()
            .into_iter()
            .find(|card| card.id == CARD)
            .expect("E168 must join the collected per-card pool");
        assert_eq!(collected, card_definition());
        let set = card_set_for_game(2, true);
        let card = set
            .definition(CARD)
            .expect("E168 must join the game card set");
        assert_eq!(card.effects, card_definition().effects);
    }

    #[test]
    fn e168_wood_unoccupied_rooms_gain_sheep_at_round_start() {
        let (mut game, owner) = setup(House::Wood, 2, 4);
        assert_eq!(game.public.players[owner].animal_count(Animal::Sheep), 0);
        game.start_round().expect("advance to round 2");
        assert_eq!(
            game.public.players[owner].animal_count(Animal::Sheep),
            2,
            "4 wood rooms - 2 family = 2 unoccupied rooms -> 2 sheep"
        );
        assert_eq!(game.public.players[owner].animal_count(Animal::Boar), 0);
        assert_eq!(game.public.players[owner].animal_count(Animal::Cattle), 0);
    }

    #[test]
    fn e168_clay_unoccupied_rooms_gain_boar_at_round_start() {
        let (mut game, owner) = setup(House::Clay, 2, 3);
        game.start_round().expect("advance to round 2");
        assert_eq!(
            game.public.players[owner].animal_count(Animal::Boar),
            1,
            "3 clay rooms - 2 family = 1 unoccupied room -> 1 boar"
        );
        assert_eq!(game.public.players[owner].animal_count(Animal::Sheep), 0);
        assert_eq!(game.public.players[owner].animal_count(Animal::Cattle), 0);
    }

    #[test]
    fn e168_stone_unoccupied_rooms_gain_cattle_at_round_start() {
        let (mut game, owner) = setup(House::Stone, 3, 5);
        game.start_round().expect("advance to round 2");
        assert_eq!(
            game.public.players[owner].animal_count(Animal::Cattle),
            2,
            "5 stone rooms - 3 family = 2 unoccupied rooms -> 2 cattle"
        );
        assert_eq!(game.public.players[owner].animal_count(Animal::Sheep), 0);
        assert_eq!(game.public.players[owner].animal_count(Animal::Boar), 0);
    }

    #[test]
    fn e168_no_unoccupied_room_gains_nothing() {
        // Family fills every room: rooms == family -> nothing gained.
        let (mut game, owner) = setup(House::Wood, 3, 3);
        game.start_round().expect("advance to round 2");
        assert_eq!(game.public.players[owner].animal_total(), 0);
        // Family exceeds rooms: floored at zero, still nothing gained.
        let (mut game, owner) = setup(House::Stone, 4, 2);
        game.start_round().expect("advance to round 2");
        assert_eq!(game.public.players[owner].animal_total(), 0);
    }
}
