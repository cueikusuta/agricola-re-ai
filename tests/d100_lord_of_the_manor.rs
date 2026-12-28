use agricola_re_ai::cards::{
    card_set_for_game, end_game_bonus, CardEffect, CardKind, ScoreBonusRule,
};
use agricola_re_ai::model::{Animal, Crop, Pasture, Player, Tile};
use agricola_re_ai::score::ScoringInput;

const CARD: &str = "D100";

fn cards() -> agricola_re_ai::cards::CardSet {
    card_set_for_game(4, true)
}

fn bonus(set: &agricola_re_ai::cards::CardSet, player: &Player) -> i32 {
    end_game_bonus(set, ScoringInput::new(player, 0))
}

fn add_fields(player: &mut Player, count: usize) {
    for cell in player.farm.iter_mut().skip(1).take(count) {
        cell.tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
    }
}

fn add_pastures(player: &mut Player, count: usize) {
    for index in 0..count {
        player.pastures.push(Pasture {
            id: index as u8,
            cells: vec![10 + index * 2, 11 + index * 2],
            animal: None,
            quantity: 0,
        });
    }
}

fn add_fenced_stables(player: &mut Player, count: usize) {
    for cell in player.farm.iter_mut().skip(10).take(count) {
        cell.stable = true;
        cell.tile = Tile::Pasture { id: 10 };
    }
}

#[test]
fn d100_definition_matches_the_printed_occupation() {
    let set = cards();
    let definition = set.definition(CARD).expect("D100 must be in the card set");
    assert_eq!(definition.kind, CardKind::Occupation);
    assert!(definition.cost.is_empty(), "D100 is free");
    assert_eq!(definition.points, 0, "no printed victory points");
    assert_eq!(definition.effects.len(), 1);
    assert!(matches!(
        definition.effects[0],
        CardEffect::EndGameBonus {
            rule: ScoreBonusRule::CategoriesAtMaxFour
        }
    ));
}

#[test]
fn d100_gains_one_point_for_each_maxed_scoring_category() {
    let set = cards();
    let mut player = Player::new(0, 0);
    player.played_cards.push(CARD.into());
    assert_eq!(bonus(&set, &player), 0);

    // Four fields are worth 3 points, so the category is not maxed yet.
    add_fields(&mut player, 4);
    assert_eq!(bonus(&set, &player), 0);

    // Five fields are worth the maximum 4 points.
    add_fields(&mut player, 1);
    assert_eq!(bonus(&set, &player), 1);

    // A second maxed category (four pastures) adds one more point.
    add_pastures(&mut player, 4);
    assert_eq!(bonus(&set, &player), 2);

    // The card belongs to its owner only.
    let without = Player::new(1, 0);
    assert_eq!(bonus(&set, &without), 0);
}

#[test]
fn d100_counts_all_eight_max_four_categories_and_ignores_other_state() {
    let set = cards();
    let mut player = Player::new(0, 0);
    player.played_cards.push(CARD.into());

    add_fields(&mut player, 5);
    add_pastures(&mut player, 4);
    add_fenced_stables(&mut player, 4);
    player.pastures[0].animal = Some(Animal::Sheep);
    player.pastures[0].quantity = 8;
    player.pastures[1].animal = Some(Animal::Boar);
    player.pastures[1].quantity = 7;
    player.pastures[2].animal = Some(Animal::Cattle);
    player.pastures[2].quantity = 6;
    player.supply.grain = 8;
    player.supply.vegetable = 4;

    assert_eq!(
        bonus(&set, &player),
        8,
        "fields, pastures, grain, vegetables, sheep, boar, cattle and fenced stables"
    );

    // Uncapped game state does not add further categories to D100's count.
    player.family = 5;
    player.supply.food = 20;
    assert_eq!(bonus(&set, &player), 8);
}
