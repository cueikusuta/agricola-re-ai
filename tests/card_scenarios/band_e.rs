//! Band E card scenario tests (B6 V12+V06 cards: E135, E160, E167, plus V12 SpaceUseTax).

use super::harness::Scenario;
use agricola_re_ai::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use agricola_re_ai::engine::Detail;
use agricola_re_ai::model::{Animal, Crop, Good, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::player_scoring::TriggerActorScope;

// ---------------------------------------------------------------------------
// E135 ピクルス作り (Pickler):
//   on_play: remaining complete rounds 3/6/9 -> 2/3/4 wood (single tier).
//   end_scoring: all players tied for most total vegetables (supply + fields) get +2 pts.
// ---------------------------------------------------------------------------

#[test]
fn e135_on_play_wood_and_scoring_tie_and_no_recipient() {
    // 1. On-play wood tier (round 5 -> 9 complete rounds remaining -> +4 wood)
    {
        let mut s = Scenario::new(3);
        s.set_round(6)
            .set_good(0, Good::Wood, 0)
            .give_hand_card(0, "E135");
        s.play_occupation("E135").expect("E135 plays free");
        assert_eq!(s.good(0, Good::Wood), 4);
    }

    // 2. End scoring: tie between player 1 (supply 2 + field 1 = 3) and player 2 (supply 3 = 3),
    //    while owner (player 0) only has 1 -> BOTH tied players get +2, owner gets 0.
    {
        let mut s = Scenario::new(3);
        s.place_played_card(0, "E135")
            .set_good(0, Good::Vegetable, 1)
            .set_good(1, Good::Vegetable, 2)
            .set_field(1, 2, Some((Crop::Vegetable, 1)))
            .set_good(2, Good::Vegetable, 3);
        let st = s.standings();
        assert_eq!(st.scores[0].categories["card_bonus"], 0);
        assert_eq!(st.scores[1].categories["card_bonus"], 2);
        assert_eq!(st.scores[2].categories["card_bonus"], 2);
    }

    // 3. End scoring: nobody has any vegetables -> 0 recipients (nobody gets +2).
    {
        let mut s = Scenario::new(3);
        s.place_played_card(0, "E135");
        let st = s.standings();
        for score in st.scores.iter().take(3) {
            assert_eq!(score.categories["card_bonus"], 0);
        }
    }
}

// ---------------------------------------------------------------------------
// E160 海藻集め (Kelp Gatherer):
//   When another player uses Fishing, acting player gains +1 food and owner gains +1 vegetable.
//   Does NOT fire when the owner uses Fishing.
// ---------------------------------------------------------------------------

#[test]
fn e160_other_player_fishing_grants_actor_and_owner() {
    let mut s = Scenario::new(3);
    s.place_played_card(0, "E160")
        .set_good(0, Good::Vegetable, 0)
        .set_good(1, Good::Food, 0)
        .set_good(2, Good::Food, 0);

    // Player 0 uses Forest (turn advances to Player 1)
    s.must_apply(Space::Forest, Detail::None);
    assert_eq!(s.game.public.active_player, 1);

    // Player 1 uses Fishing (1 accumulated food + 1 bonus from E160 = 2 food; owner gets +1 veg)
    let fish_accum = s.game.public.accumulations[&Space::Fishing];
    s.must_apply(Space::Fishing, Detail::None);
    assert_eq!(s.good(1, Good::Food), fish_accum + 1);
    assert_eq!(s.good(0, Good::Vegetable), 1);
    // Unaffected player 2 gets nothing
    assert_eq!(s.good(2, Good::Food), 0);
}

#[test]
fn e160_owner_using_fishing_does_not_trigger() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "E160")
        .set_good(0, Good::Food, 0)
        .set_good(0, Good::Vegetable, 0);
    let fish_accum = s.game.public.accumulations[&Space::Fishing];
    s.must_apply(Space::Fishing, Detail::None);
    assert_eq!(s.good(0, Good::Food), fish_accum);
    assert_eq!(s.good(0, Good::Vegetable), 0);
}

// ---------------------------------------------------------------------------
// E167 酪農家 (Dairy Crier):
//   On play: each player (in turn order starting from active player) independently chooses
//   2 food or 2 sheep; after all players choose, owner gains 1 cattle.
// ---------------------------------------------------------------------------

#[test]
fn e167_each_affected_player_chooses_independently_in_turn_order() {
    let mut s = Scenario::new(3);
    // Give every player a 2-cell pasture (capacity 4) so sheep/cattle placement succeeds.
    s.add_pasture(0, 0, vec![2, 3], None, 0)
        .add_pasture(0, 1, vec![7, 8], None, 0) // spare pasture for owner's cattle
        .add_pasture(1, 0, vec![2, 3], None, 0)
        .add_pasture(2, 0, vec![2, 3], None, 0)
        .set_good(0, Good::Food, 0)
        .set_good(1, Good::Food, 0)
        .set_good(2, Good::Food, 0)
        .give_hand_card(0, "E167");

    // Player 0 plays E167 via Lessons using interactive decision API
    let t0 = s
        .apply_with_decisions(
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E167".into(),
            },
        )
        .expect("E167 should pause for player 0's choice");
    let p0_decision = match t0 {
        Transition::Paused(d) => d,
        Transition::Completed => panic!("expected pause for player 0"),
    };
    assert_eq!(p0_decision.player, 0);
    assert!(matches!(
        p0_decision.kind,
        PendingKind::AffectedPlayerChoice { .. }
    ));

    // Player 0 chooses option 1 (2 sheep)
    let t1 = s
        .resolve_pending(PendingResolution::AffectedPlayerChoice { option_index: 1 })
        .expect("player 0 choice should advance to player 1");
    let p1_decision = match t1 {
        Transition::Paused(d) => d,
        Transition::Completed => panic!("expected pause for player 1"),
    };
    assert_eq!(p1_decision.player, 1);

    // Player 1 chooses option 0 (2 food)
    let t2 = s
        .resolve_pending(PendingResolution::AffectedPlayerChoice { option_index: 0 })
        .expect("player 1 choice should advance to player 2");
    let p2_decision = match t2 {
        Transition::Paused(d) => d,
        Transition::Completed => panic!("expected pause for player 2"),
    };
    assert_eq!(p2_decision.player, 2);

    // Player 2 chooses option 1 (2 sheep) -> queue completes, owner gets 1 cattle, turn advances!
    let t3 = s
        .resolve_pending(PendingResolution::AffectedPlayerChoice { option_index: 1 })
        .expect("player 2 choice should complete E167 play");
    assert!(matches!(t3, Transition::Completed));

    assert_eq!(s.player(0).animal_count(Animal::Sheep), 2);
    assert_eq!(s.player(0).animal_count(Animal::Cattle), 1);
    assert_eq!(s.good(0, Good::Food), 0);

    assert_eq!(s.good(1, Good::Food), 2);
    assert_eq!(s.player(1).animal_count(Animal::Sheep), 0);

    assert_eq!(s.player(2).animal_count(Animal::Sheep), 2);
    assert_eq!(s.good(2, Good::Food), 0);

    // Turn must have advanced to player 1 after Lessons completed
    assert_eq!(s.game.public.active_player, 1);
}

// ---------------------------------------------------------------------------
// V12 SpaceUseTax foundation: mandatory pre-use tax blocks 0-food opponents
// and transfers food from paying opponents to the owner (owner exempt).
// ---------------------------------------------------------------------------

#[test]
fn v12_space_use_tax_transfers_or_blocks_unaffordable_opponent() {
    let tax_card = CardDefinition {
        use_limit: None,
        id: "TAX_TEST".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::SpaceUseTax {
            space: Space::Forest,
            actor_scope: TriggerActorScope::OtherPlayerOnly,
            cost: vec![(Good::Food, 1)],
            if_cannot_pay_illegal: true,
        }],
        post_play: PostPlayDestination::PlayedArea,
    };

    let mut s = Scenario::with_extra_cards(3, vec![tax_card]);
    s.place_played_card(0, "TAX_TEST")
        .set_good(0, Good::Food, 0)
        .set_good(1, Good::Food, 0) // cannot pay tax
        .set_good(2, Good::Food, 2); // can pay tax

    // Player 0 (owner) is exempt from own tax and uses DayLaborer to pass turn to Player 1
    assert!(s.game.available_spaces().contains(&Space::Forest));
    s.must_apply(Space::DayLaborer, Detail::None);
    assert_eq!(s.game.public.active_player, 1);

    // Player 1 has 0 food -> Forest is illegal
    assert!(!s.game.available_spaces().contains(&Space::Forest));
    assert!(s.apply(Space::Forest, Detail::None).is_err());

    // Player 1 takes ClayPit instead -> turn moves to Player 2
    s.must_apply(Space::ClayPit, Detail::None);
    assert_eq!(s.game.public.active_player, 2);

    // Player 2 has 2 food -> Forest is legal, pays 1 food to Player 0
    assert!(s.game.available_spaces().contains(&Space::Forest));
    let owner_food_before = s.good(0, Good::Food);
    s.must_apply(Space::Forest, Detail::None);
    assert_eq!(s.good(2, Good::Food), 1);
    assert_eq!(s.good(0, Good::Food), owner_food_before + 1);
}
