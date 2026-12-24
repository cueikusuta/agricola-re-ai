// C050 厩の庭 (Stable Yard) — per-card definition. Plain line comments only:
// this file is pulled in via `include!` inside a generated `mod` block, where
// inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row C050, in our own words): a
// minor improvement with no cost and 1 printed point, playable only while the
// owner has at least 3 stables and 3 pastures. When played, gain 1 food per
// round that has not yet started. Anytime on the owner's own turn, before or
// after the work phase and without a use limit, one sheep and one boar from
// the farm may together be exchanged for one cattle.
//
// Cost, prerequisite, points and both effects agree between the ledger row
// and data/bga-card-specs/C050.json; the review status stays untouched. The
// exchange rides the existing farm-animal exchange contract
// (`FarmAnimalExchangeRule`): payment and housing are chosen together, and
// the printed cattle-only reward is pinned by
// `AnytimeActionKind::valid_exchange` in both registry entry points
// (`CardSet::validate` and `CardRegistryBuilder::freeze`). The boar is paid
// first on a projection so the freed pen may receive the cattle.
// Test contract: data/bga-card-tests/C050.json.

use crate::cards::*;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C050".into(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 1,
        effects: vec![
            CardEffect::Prerequisite { rule: CardRequirement::MinimumStables(3) },
            CardEffect::Prerequisite { rule: CardRequirement::PastureCount(3) },
            CardEffect::OnPlayGainPerRemainingRound { good: Good::Food, amount: 1, bonus_points: 0 },
            CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![
                    AnytimeWindowKind::OwnTurnBeforeWork,
                    AnytimeWindowKind::OwnTurnAfterWork,
                ],
                frequency: AnytimeFrequency::Unlimited,
                commit_boundary: CommitBoundary::ReversibleUntilBarrier,
                triggers_downstream: false,
                action: AnytimeActionKind::FarmExchange(AnytimeExchange::StableYard { receive_animals: vec![Animal::Cattle] }),
            }),
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

use crate::action_timing_ops::{remove_farm_animal_at, FarmAnimalExchangeOption, FarmAnimalExchangeRule};
use crate::engine::AnytimePayload;

// Pay the boar first on a projection. The existing farm exchange then
// removes the selected sheep before testing the chosen cattle destination.
fn trade(receive_animals: &[Animal]) -> FarmAnimalExchangeRule {
    FarmAnimalExchangeRule {
        card_id: "C050".into(),
        give_animal: Animal::Sheep,
        give_amount: 1,
        receive_options: receive_animals.iter().map(|&animal| {
            FarmAnimalExchangeOption::Animal { animal, amount: 1 }
        }).collect(),
    }
}

pub(crate) fn choices(p: &Player, animals: &[Animal], defs: &[CardDefinition]) -> Vec<AnytimePayload> {
    let mut choices = Vec::new();
    for (boar, _) in crate::hints::animal_locations(p, Animal::Boar) {
        let mut projected = p.clone();
        if remove_farm_animal_at(&mut projected, Animal::Boar, Some(&boar)).is_ok() {
            for sheep_trade in trade(animals).legal_choices(&projected, defs) {
                choices.push(AnytimePayload::StableYard { boar: boar.clone(), sheep_trade });
            }
        }
    }
    choices
}

pub(crate) fn apply(p: &mut Player, animals: &[Animal], payload: &AnytimePayload, defs: &[CardDefinition]) -> Result<(), String> {
    let AnytimePayload::StableYard { boar, sheep_trade } = payload else {
        return Err("expected sheep, boar and cattle housing".into());
    };
    let mut next = p.clone();
    remove_farm_animal_at(&mut next, Animal::Boar, Some(boar))?;
    trade(animals).apply_choice(&mut next, sheep_trade, defs)?;
    *p = next;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card_events::dispatch_play;
    use crate::card_pool::CardReview;
    use crate::cards::{can_play, CardState};
    use crate::engine::FreeAction;
    use crate::model::{Config, Game, Pasture};
    use crate::registry::CardRegistryBuilder;
    use std::collections::{BTreeMap, BTreeSet};

    #[test]
    fn animal_only_rewards_are_checked_in_both_validators() {
        for (animals, valid) in [
            (vec![Animal::Cattle], true),
            (vec![], false),
            (vec![Animal::Sheep], false),
            (vec![Animal::Cattle; 31], false),
        ] {
            let mut card = card_definition();
            let Some(CardEffect::Anytime(spec)) = card.effects.last_mut() else { panic!() };
            spec.action = AnytimeActionKind::FarmExchange(AnytimeExchange::StableYard {
                receive_animals: animals,
            });
            let mut set = verified_basic_card_set(2).unwrap();
            set.definitions.push(card.clone());
            assert_eq!(set.validate(2).is_ok(), valid);
            let built = CardRegistryBuilder::new().add_card(
                card.id, card.kind, card.cost, card.points, card.effects,
                card.use_limit, card.post_play, CardReview::unverified("C050"),
            ).and_then(CardRegistryBuilder::freeze);
            assert_eq!(built.is_ok(), valid);
        }
    }

    /// A player whose farm satisfies the printed prerequisite: 3 stables and
    /// 3 pastures.
    fn player_with_prerequisites() -> Player {
        let mut player = Player::new(0, 0);
        for cell in [1, 2, 3] {
            player.farm[cell].stable = true;
        }
        for id in 0..3u8 {
            player.pastures.push(Pasture {
                id,
                cells: vec![6 + usize::from(id)],
                animal: None,
                quantity: 0,
            });
        }
        player
    }

    /// Pays the printed cost (none for C050), moves the card into the played
    /// area and runs the production on-play dispatch for a single player,
    /// mirroring the B076 harness in this directory.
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

    #[test]
    fn printed_prerequisite_gates_play_and_printed_points_stay_at_one() {
        let card = card_definition();
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 1);
        let set = CardSet {
            definitions: vec![card.clone()],
        };
        let plain = Player::new(0, 0);
        assert!(!can_play(&set, &card, &plain, 7, 0));
        let mut two_pastures = player_with_prerequisites();
        two_pastures.pastures.pop();
        assert!(!can_play(&set, &card, &two_pastures, 7, 0));
        let complete = player_with_prerequisites();
        assert!(can_play(&set, &card, &complete, 7, 0));
    }

    #[test]
    fn playing_grants_one_food_per_round_not_yet_started() {
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let mut player = player_with_prerequisites();
        play_card_in_round(&set, &mut player, "C050", 7).unwrap();
        assert_eq!(player.supply.get(Good::Food), 7);
        let mut late = player_with_prerequisites();
        play_card_in_round(&set, &mut late, "C050", 14).unwrap();
        assert_eq!(late.supply.get(Good::Food), 0);
    }

    fn setup() -> Game {
        let card = all_per_card_definitions()
            .into_iter()
            .find(|card| card.id == "C050")
            .unwrap();
        let projected = default_registry()
            .get_by_external("C050")
            .unwrap()
            .to_card_definition_for_players(4);
        assert_eq!(projected.points, card.points);
        let card = projected;
        let mut definitions = vec![card.clone()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            for i in 0..28 {
                definitions.push(CardDefinition {
                    id: format!("PAD_{kind:?}_{i}"),
                    kind,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    use_limit: None,
                    post_play: PostPlayDestination::PlayedArea,
                });
            }
        }
        let config = Config {
            players: 4,
            seed: 631,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, CardSet { definitions }).unwrap();
        for hand in &mut game.cards.hands {
            hand.retain(|c| c != "C050");
        }
        game.cards.undealt.retain(|c| c != "C050");
        game.public.active_player = 0;
        let p = &mut game.public.players[0];
        p.played_cards.push("C050".into());
        p.card_points = card.points;
        p.supply.food = 0;
        game
    }

    fn first(game: &Game) -> FreeAction {
        game.legal_anytime_actions(0).into_iter().next().unwrap()
    }

    fn reject(game: &mut Game, action: FreeAction) {
        let hash = game.state_hash();
        assert!(game.apply_free(0, action).is_err());
        assert_eq!(hash, game.state_hash());
    }

    #[test]
    fn farm_animals_are_paid_before_housing_the_reward() {
        let mut game = setup();
        let p = &mut game.public.players[0];
        p.pet = Some(Animal::Sheep);
        // Without a boar on the farm there is nothing to pay, so no exchange
        // choice may be offered even though the pet sheep is available.
        assert!(game.legal_anytime_actions(0).is_empty());
        game.public.players[0].farm[2].stable = true;
        game.public.players[0].farm[2].stable_animal = Some(Animal::Boar);
        let action = first(&game);
        game.apply_free(0, action.clone()).unwrap();
        let p = &game.public.players[0];
        assert_eq!(p.animal_count(Animal::Cattle), 1);
        assert_eq!(p.animal_count(Animal::Sheep), 0);
        assert_eq!(p.animal_count(Animal::Boar), 0);
        // Both payments are gone: replaying the same payload must fail
        // without changing any state.
        reject(&mut game, action);
    }
}
