use crate::cards::{CardDefinition, CardKind, PostPlayDestination};
use crate::model::{Good, Improvement, Player};

/// One instance per feeding, shared by vegetables and all livestock passes.
#[derive(Default)]
pub(crate) struct CookingExtension {
    hearths: usize,
    fireplaces: usize,
}

impl CookingExtension {
    pub(crate) fn new(player: &Player) -> Self {
        let mut available = Self::default();
        if player.played_cards.iter().any(|id| id == "C062") {
            for improvement in &player.improvements {
                match improvement {
                    Improvement::Hearth4 | Improvement::Hearth5 => available.hearths += 1,
                    Improvement::Fireplace2 | Improvement::Fireplace3 => available.fireplaces += 1,
                    _ => {}
                }
            }
        }
        available
    }

    // Use the best remaining doubled rate. On ties (sheep), preserve the hearth.
    pub(crate) fn cook(&mut self, best: u32, fireplace: u32) -> u32 {
        if self.hearths > 0 && (best > fireplace || self.fireplaces == 0) {
            self.hearths -= 1;
            2 * best
        } else if self.fireplaces > 0 {
            self.fireplaces -= 1;
            2 * fireplace
        } else {
            best
        }
    }
}


/// Returns the CardDefinition for C062 (Cooking Hearth Extension).
///
/// Minor improvement, cost 2 clay, no prerequisite, 0 printed points,
/// played_area. The harvest doubling is applied by the engine feeding
/// phase, so the effect vector stays empty by design.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C062".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Clay, 2)],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::breeding::BreedingPlan;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, verified_band_c_cards, CardKind,
        CardSet,
    };
    use crate::harvest::{FeedSource, FeedingPlan};
    use crate::model::{pasture_border, Animal, Config, Game, Good, Improvement, Pasture, Player, Tile};

    const CARD: &str = "C062";
    #[test]
    fn c062_registered_exactly_once_and_playable_for_two_clay() {
        assert_eq!(all_per_card_definitions().iter().filter(|c| c.id == CARD).count(), 1);
        assert_eq!(verified_band_c_cards().iter().filter(|c| c.id == CARD).count(), 1);
        for players in 2..=4 {
            assert!(card_set_for_game(players, true).definition(CARD).is_some());
        }
        let set = CardSet { definitions: vec![card_definition()] };
        let def = card_definition();
        assert_eq!(def.kind, CardKind::MinorImprovement);
        assert_eq!(def.cost, vec![(Good::Clay, 2)]);
        assert_eq!(def.points, 0);
        let mut p = Player::new(0, 0);
        assert!(!can_play(&set, &def, &p, 1, 0), "needs 2 clay");
        p.supply.set(Good::Clay, 2);
        assert!(can_play(&set, &def, &p, 1, 0));
        assert!(can_play(&set, &def, &p, 14, 0));
    }

    fn game_with(owned: bool, improvements: &[Improvement]) -> Game {
        let mut game = Game::new(Config::default());
        game.replace_card_set(CardSet::new(vec![card_definition()]));
        game.public.round = 4;
        let p0 = &mut game.public.players[0];
        if owned {
            p0.played_cards.push(CARD.into());
        }
        p0.improvements = improvements.to_vec();
        // Game::new seeds the start player with 2 food (3 for others);
        // start from zero so leftovers measure only the conversions
        // under test, not the trimmed initial stock.
        p0.supply.food = 0;
        game.public.players[1].supply.food = 4;
        game
    }

    fn harvest(game: &mut Game, first: FeedSource) {
        // validate() requires every source exactly once; put the source
        // under test first and keep the default order for the rest.
        let mut priorities: Vec<FeedSource> = FeedSource::ALL
            .into_iter()
            .filter(|source| *source != first)
            .collect();
        priorities.insert(0, first);
        let mut feeding = vec![FeedingPlan::default(); 2];
        feeding[0] = FeedingPlan { priorities, preserve_pairs_first: false, ..Default::default() };
        // Breeding eligibility is judged after feeding, and every case
        // here leaves a post-feeding sheep count below the threshold
        // (0 or 1), so no birth decision is eligible. A pre-feeding
        // simple() plan would wrongly demand one for the 3-sheep case.
        let breeding: Vec<BreedingPlan> = game
            .public
            .players
            .iter()
            .map(|_| BreedingPlan {
                births: Vec::new(),
                before_birth: None,
                e090_plows: 0,
            })
            .collect();
        game.harvest(&feeding, &breeding).expect("harvest succeeds");
    }

    fn add_pasture(game: &mut Game, id: u8, cells: &[usize], animal: Animal, quantity: u32) {
        let p = &mut game.public.players[0];
        for &cell in cells {
            p.farm[cell].tile = Tile::Pasture { id };
        }
        p.fences.extend(pasture_border(cells));
        p.pastures.push(Pasture { id, cells: cells.to_vec(), animal: Some(animal), quantity });
    }

    /// C062-normal: 1 sheep cooked at Fireplace2 (base 2) doubles to 4,
    /// exactly covering a family of 2 (owed 4) with no begging marker.
    #[test]
    fn c062_normal_sheep_doubles_to_four_food() {
        let mut game = game_with(true, &[Improvement::Fireplace2]);
        add_pasture(&mut game, 1, &[0, 1], Animal::Sheep, 1);
        harvest(&mut game, FeedSource::Sheep);
        let p = &game.public.players[0];
        assert_eq!(p.begging, 0, "doubled sheep (2+2) covers the meal");
        assert_eq!(p.supply.food, 0);
        assert_eq!(p.animal_count(Animal::Sheep), 0);
    }

    /// Without the played card the same sheep yields only 2. The engine
    /// records every unmet food as a begging marker (`begging += owed`),
    /// so 2 owed food leaves 2 markers.
    #[test]
    fn c062_not_played_sheep_yields_base_only() {
        let mut game = game_with(false, &[Improvement::Fireplace2]);
        add_pasture(&mut game, 1, &[0, 1], Animal::Sheep, 1);
        harvest(&mut game, FeedSource::Sheep);
        let p = &game.public.players[0];
        assert_eq!(p.begging, 2, "base 2 leaves 2 owed");
        assert_eq!(p.supply.food, 0);
    }

    /// C062-once-per-improvement: family of 3 owes 6. First sheep 2+2,
    /// second sheep base 2 only; the third sheep is never touched.
    #[test]
    fn c062_doubles_only_first_conversion_per_improvement() {
        let mut game = game_with(true, &[Improvement::Fireplace2]);
        game.public.players[0].family = 3;
        add_pasture(&mut game, 1, &[0, 1], Animal::Sheep, 3);
        harvest(&mut game, FeedSource::Sheep);
        let p = &game.public.players[0];
        assert_eq!(p.begging, 0);
        assert_eq!(p.supply.food, 0, "second conversion must not double");
        assert_eq!(p.animal_count(Animal::Sheep), 1);
    }

    /// Vegetable path: first vegetable at fireplace rate 2 doubles;
    /// a second owned improvement doubles a second vegetable.
    #[test]
    fn c062_vegetable_doubles_once_per_improvement() {
        let mut game = game_with(true, &[Improvement::Fireplace2]);
        game.public.players[0].supply.vegetable = 2;
        harvest(&mut game, FeedSource::Vegetables);
        let p = &game.public.players[0];
        assert_eq!(p.begging, 0, "2 + doubled 2 covers owed 4");
        assert_eq!(p.supply.vegetable, 1, "second vegetable untouched");
        assert_eq!(p.supply.food, 0);

        let mut game = game_with(true, &[Improvement::Fireplace2, Improvement::Fireplace3]);
        game.public.players[0].family = 3;
        game.public.players[0].supply.vegetable = 3;
        harvest(&mut game, FeedSource::Vegetables);
        let p = &game.public.players[0];
        assert_eq!(p.begging, 0);
        assert_eq!(p.supply.vegetable, 1);
        assert_eq!(p.supply.food, 2, "two base yields + two doubled extras = 8, owed 6");
    }

    /// C062-no-cooking-improvement: card played but no pot improvement,
    /// vegetables convert raw 1:1 and nothing doubles.
    #[test]
    fn c062_without_cooking_improvement_nothing_doubles() {
        let mut game = game_with(true, &[]);
        game.public.players[0].supply.vegetable = 2;
        harvest(&mut game, FeedSource::Vegetables);
        let p = &game.public.players[0];
        assert_eq!(p.supply.vegetable, 0);
        assert_eq!(p.supply.food, 0);
        assert_eq!(p.begging, 2, "raw 1:1 conversions leave 2 owed");
    }

    #[test]
    fn c062_mixed_improvements_double_their_own_rates() {
        let mut game = game_with(true, &[Improvement::Fireplace2, Improvement::Hearth4]);
        game.public.players[0].family = 4;
        game.public.players[0].supply.vegetable = 2;
        harvest(&mut game, FeedSource::Vegetables);
        assert_eq!(game.public.players[0].supply.food, 2); // 6 + 4 - 8
    }

    #[test]
    fn c062_one_use_shared_across_sources_and_renewed_next_harvest() {
        let mut game = game_with(true, &[Improvement::Fireplace2]);
        game.public.players[0].family = 3;
        game.public.players[0].supply.vegetable = 1;
        game.public.players[0].pet = Some(Animal::Sheep);
        harvest(&mut game, FeedSource::Vegetables);
        let p = &game.public.players[0];
        assert_eq!((p.begging, p.supply.food, p.pet), (0, 0, None));
        game.public.round = 7;
        game.public.players[0].supply.vegetable = 1;
        harvest(&mut game, FeedSource::Vegetables);
        assert_eq!(game.public.players[0].begging, 2);
    }
}
