//! #2318 score candidate, not standard registration.
use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardEffect, CardKind, PostPlayDestination, ScoreBonusRule,
};
use agricola_re_ai::model::{Crop, Good, Player, Tile};
use agricola_re_ai::score::score_with_cards;

#[test]
fn d031_counts_mixed_supply_and_field_pairs_then_rounds_the_total_once() {
    let mut cards = card_set_for_game(2, true);
    assert!(
        cards.definition("D031").is_none(),
        "no standard registration"
    );
    cards.definitions.push(CardDefinition {
        id: "D031".into(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1), (Good::Stone, 2)],
        points: 1,
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
        effects: vec![CardEffect::EndGameBonus {
            rule: ScoreBonusRule::CropPairsHalfRoundedUp,
        }],
    });
    for (grain, vegetables, bonus) in [(0, 4, 0), (6, 1, 1), (2, 5, 1), (7, 3, 2), (4, 4, 2)] {
        let mut p = Player::new(0, 0);
        let g_on_field = grain.min(2);
        let v_on_field = vegetables.min(2);
        p.supply.set(Good::Grain, grain - g_on_field);
        p.supply.set(Good::Vegetable, vegetables - v_on_field);
        for (cell, crop, remaining) in [
            (2, Crop::Grain, g_on_field),
            (3, Crop::Vegetable, v_on_field),
        ] {
            if remaining != 0 {
                p.farm[cell].tile = Tile::Field {
                    crop: Some(crop),
                    remaining: remaining as u8,
                };
            }
        }
        let no_card = score_with_cards(&p, &cards);
        p.played_cards.push("D031".into());
        // Ordinary purchase records the printed point separately.
        p.card_points = 1;
        let with_card = score_with_cards(&p, &cards);
        assert_eq!(with_card.categories["card_bonus"], bonus);
        assert_eq!(with_card.total - no_card.total, 1 + bonus);
    }
    // A real virtual crop field is counted, but unrelated goods placed on
    // another card do not become either field plants or player supply.
    use agricola_re_ai::card_field::{
        register_card_field, sow_card_field, CardFieldCrop, CardFieldSpec,
    };
    use agricola_re_ai::model::{Config, Game};
    use std::collections::BTreeMap;
    let mut game = Game::new(Config::default());
    let p = &mut game.public.players[0];
    p.played_cards.push("D031".into());
    p.supply.set(Good::Grain, 2);
    p.supply.set(Good::Vegetable, 1);
    register_card_field(p, CardFieldSpec::vegetable_only("C070")).unwrap();
    assert_eq!(score_with_cards(p, &cards).categories["card_bonus"], 1);
    sow_card_field(p, "C070", 0, CardFieldCrop::Vegetable, false).unwrap();
    assert_eq!(p.supply.vegetable, 0);
    assert_eq!(score_with_cards(p, &cards).categories["card_bonus"], 1);
    game.public.card_accumulations.insert(
        0,
        BTreeMap::from([(
            "unrelated-storage".into(),
            BTreeMap::from([(Good::Grain, 99), (Good::Vegetable, 99)]),
        )]),
    );
    assert_eq!(
        score_with_cards(&game.public.players[0], &cards).categories["card_bonus"],
        1
    );
}
