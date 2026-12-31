// C134 牛の王子 — data/bga-card-base-ledger.csv
use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C134".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::EndGameBonus {
            rule: crate::cards::ScoreBonusRule::CattleOnFarmSpaceWithCattle,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{end_game_bonus, CardSet};
    use crate::model::{Animal, Player};

    const CARD: &str = "C134";

    fn c134_set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    fn owner_with_c134() -> Player {
        let mut player = Player::new(0, 0);
        player.played_cards = vec![CARD.to_owned()];
        player
    }

    #[test]
    fn c134_definition_is_an_occupation_with_the_cattle_space_bonus() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, crate::cards::CardKind::Occupation);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        assert_eq!(
            definition.effects,
            vec![crate::cards::CardEffect::EndGameBonus {
                rule: crate::cards::ScoreBonusRule::CattleOnFarmSpaceWithCattle,
            }]
        );
    }

    #[test]
    fn c134_scores_one_point_per_farm_space_with_cattle() {
        let set = c134_set();
        let mut player = owner_with_c134();
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&player, 0)),
            0,
            "no cattle means no bonus"
        );
        player.farm[0].stable_animal = Some(Animal::Cattle);
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&player, 0)),
            1
        );
        player.farm[1].stable_animal = Some(Animal::Cattle);
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&player, 0)),
            2,
            "one bonus point per farm space holding cattle"
        );
        player.farm[2].stable_animal = Some(Animal::Sheep);
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&player, 0)),
            2,
            "spaces holding other animals do not count"
        );
        player.pastures.push(crate::model::Pasture {
            id: 0,
            cells: vec![3, 4],
            animal: Some(Animal::Cattle),
            quantity: 1,
        });
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&player, 0)),
            3,
            "a fenced pasture holding cattle also scores one point"
        );
    }

    #[test]
    fn c134_caps_the_bonus_at_one_point_per_space() {
        assert_eq!(
            crate::scoring_and_pair_ops::score_c134_cattle_prince(&[3, 1, 0, 0]),
            2,
            "a space with several cattle still scores only 1 point"
        );
        assert_eq!(
            crate::scoring_and_pair_ops::score_c134_cattle_prince(&[0, 0]),
            0
        );
    }
}
