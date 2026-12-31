use super::*;

// Resolve an optional after-worker decision created by the B017/B060
// handlers ([`handle_after_worker_spend_plow_field`],
// [`handle_after_worker_pay_to_schedule_food`],
// [`handle_after_worker_optional_exchange`]).
//
// `confirmed == false` declines the optional effect: nothing is paid and
// nothing is gained. On confirmation the effect parameters are read from the
// decision context (engine-written, so a missing or unknown field is a hard
// error rather than a silent drop) and applied to `player`:
// - B017: pay the wood, plow the field(s), and return the paid wood to the
//   used accumulation space (spec `return_to: accumulation_space`).
// - B060: pay the grain and reserve well food on the next N round spaces in
//   BOTH the source of truth (`delayed_well`) and its public mirror
//   (PR #265 Finding A), capped at round 14.
// - C126: exchange the goods.
// - A108: exchange the goods AND return the paid wood onto the used
//   accumulation space (spec `return_to: accumulation_space`).
//
// Shared by the engine's resolution arm (`Game::apply_pending_resolution`)
// and the synthetic dispatch harness, so both paths apply identical behavior.
pub fn apply_after_worker_optional_decision(
    pending: &PendingDecision,
    player: &mut Player,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    accumulations: Option<&mut BTreeMap<Space, u32>>,
    round: u8,
    confirmed: bool,
) -> Result<(), String> {
    let empty = serde_json::json!({});
    apply_after_worker_optional_decision_with_board(
        pending,
        player,
        delayed_well,
        well_food_schedule,
        accumulations,
        None,
        None,
        None,
        None,
        None,
        2,
        round,
        confirmed,
        &empty,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn apply_after_worker_optional_decision_with_board(
    pending: &PendingDecision,
    player: &mut Player,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    mut accumulations: Option<&mut BTreeMap<Space, u32>>,
    mut animal_accumulations: Option<&mut BTreeMap<Space, u32>>,
    mut space_extra_goods: Option<&mut BTreeMap<Space, BTreeMap<Good, u32>>>,
    cards: Option<&mut crate::cards::CardState>,
    card_set: Option<&CardSet>,
    immediate_extra_worker: Option<&mut Option<usize>>,
    player_count: usize,
    round: u8,
    confirmed: bool,
    res_payload: &serde_json::Value,
) -> Result<(), String> {
    // Parameters live in the Custom kind payload (the phase scan overwrites
    // `context` with resume bookkeeping).
    let crate::pending::PendingKind::Custom { payload, .. } = &pending.kind else {
        return Err("decision is not an after-worker optional effect".into());
    };
    if payload.get("type").and_then(|v| v.as_str()) != Some("after_worker_optional") {
        return Err("decision is not an after-worker optional effect".into());
    }
    if !confirmed {
        // Declined: the optional effect does not fire at all.
        return Ok(());
    }
    let card = payload
        .get("card")
        .and_then(|v| v.as_str())
        .ok_or("after-worker optional decision missing card")?;
    let action = payload
        .get("action")
        .and_then(|v| v.as_str())
        .ok_or("after-worker optional decision missing action")?;
    let get_cost = || -> Result<(Good, u32), String> {
        let cost_good: Good = payload
            .get("cost_good")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .ok_or("after-worker optional decision missing cost_good")?;
        let cost_amount = payload
            .get("cost_amount")
            .and_then(|v| v.as_u64())
            .ok_or("after-worker optional decision missing cost_amount")?
            as u32;
        Ok((cost_good, cost_amount))
    };
    let beneficiary = pending.player;
    match (card, action) {
        ("B017", "spend_plow_field") => {
            let (cost_good, cost_amount) = get_cost()?;
            let plow = payload.get("plow").and_then(|v| v.as_u64()).unwrap_or(1) as u32;
            let space_return = payload
                .get("space_return_amount")
                .and_then(|v| v.as_u64())
                .unwrap_or(u64::from(cost_amount)) as u32;
            let space: Space = payload
                .get("space")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing space")?;
            player.supply.pay(cost_good, cost_amount)?;
            for _ in 0..plow {
                player
                    .plow_field()
                    .map_err(|e| format!("plow failed: {e}"))?;
            }
            // The paid wood stays on the used accumulation space (spec
            // `return_to: accumulation_space`); contract B017-normal asserts
            // space_wood_delta +2.
            if space_return > 0 {
                let accums =
                    accumulations.ok_or("B017 accumulation return requires the public map")?;
                *accums.entry(space).or_insert(0) += space_return;
            }
            Ok(())
        }
        ("B060", "pay_to_schedule_food") => {
            let (cost_good, cost_amount) = get_cost()?;
            let rounds = payload
                .get("rounds")
                .and_then(|v| v.as_u64())
                .ok_or("after-worker optional decision missing rounds")?
                as u32;
            player.supply.pay(cost_good, cost_amount)?;
            for i in 1..=rounds {
                let target_round = round + i as u8;
                if target_round <= 14 {
                    delayed_well
                        .entry(target_round)
                        .or_default()
                        .push(beneficiary);
                    well_food_schedule
                        .entry(target_round)
                        .or_default()
                        .push(beneficiary);
                }
            }
            Ok(())
        }
        ("C126", "optional_exchange") => {
            let (cost_good, cost_amount) = get_cost()?;
            let receive_good: Good = payload
                .get("receive_good")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing receive_good")?;
            let receive_amount = payload
                .get("receive_amount")
                .and_then(|v| v.as_u64())
                .ok_or("after-worker optional decision missing receive_amount")?
                as u32;
            player.supply.pay(cost_good, cost_amount)?;
            let next = player
                .supply
                .get(receive_good)
                .checked_add(receive_amount)
                .ok_or("resource overflow")?;
            player.supply.set(receive_good, next);
            Ok(())
        }
        (_, "space_return_or_place_exchange") => {
            let (cost_good, cost_amount) = get_cost()?;
            let space: Space = payload
                .get("space")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing space")?;
            let place_on_space = payload
                .get("place_on_space")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let place_only_if_min_players = payload
                .get("place_only_if_min_players")
                .and_then(|v| v.as_u64())
                .map(|v| v as usize);
            let is_extra_good = payload
                .get("is_extra_good")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let gain_goods: Vec<(Good, u32)> = payload
                .get("gain_goods")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            let gain_animal: Option<(Animal, u32)> = payload
                .get("gain_animal")
                .and_then(|v| serde_json::from_value(v.clone()).ok());
            let gain_bonus_points = payload
                .get("gain_bonus_points")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32;
            let plow_fields = payload
                .get("plow_fields")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32;

            player.supply.pay(cost_good, cost_amount)?;
            if place_on_space && place_only_if_min_players.is_none_or(|min| player_count >= min) {
                if is_extra_good {
                    let extra = space_extra_goods.ok_or("space_extra_goods required")?;
                    let space_map = extra.entry(space).or_default();
                    *space_map.entry(cost_good).or_insert(0) += cost_amount;
                } else {
                    let accums = accumulations.ok_or("accumulations required")?;
                    *accums.entry(space).or_insert(0) += cost_amount;
                }
            }
            for (g, amt) in gain_goods {
                player.supply.gain(g, amt);
            }
            if let Some((animal, amt)) = gain_animal {
                crate::action_timing_ops::place_received_animals_default(player, animal, amt)?;
            }
            if gain_bonus_points > 0 {
                player.bonus_points += gain_bonus_points as i32;
            }
            for _ in 0..plow_fields {
                player
                    .plow_field()
                    .map_err(|e| format!("plow failed: {e}"))?;
            }
            Ok(())
        }
        (_, "place_on_other_and_extra_worker") => {
            let (give_good, give_amount) = get_cost()?;
            let other_space: Space = payload
                .get("other_space")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing other_space")?;
            let extra = space_extra_goods.ok_or("space_extra_goods required")?;
            let space_map = extra.entry(other_space).or_default();
            *space_map.entry(give_good).or_insert(0) += give_amount;
            if let Some(slot) = immediate_extra_worker {
                *slot = Some(beneficiary);
            }
            Ok(())
        }
        (_, "place_and_build_fences") => {
            let (cost_good, cost_amount) = get_cost()?;
            let space: Space = payload
                .get("space")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing space")?;
            let pastures: Vec<Vec<usize>> = res_payload
                .get("pastures")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .or_else(|| crate::policy::small_pasture(player).map(|p| vec![p]))
                .ok_or("no valid pasture to fence")?;
            let mut test_player = player.clone();
            test_player.supply.pay(cost_good, cost_amount)?;
            crate::engine::build_pastures_with_plan(&mut test_player, &pastures, None, None)?;
            *player = test_player;
            let extra = space_extra_goods.ok_or("space_extra_goods required")?;
            let space_map = extra.entry(space).or_default();
            *space_map.entry(cost_good).or_insert(0) += cost_amount;
            Ok(())
        }
        (_, "forest_return_play_free_occ") => {
            let (cost_good, cost_amount) = get_cost()?;
            let space: Space = payload
                .get("space")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing space")?;
            let cards_state = cards.ok_or("cards state required")?;
            let set = card_set.ok_or("card set required")?;
            let occ_id: String =
                if let Some(cid) = res_payload.get("card_id").and_then(|v| v.as_str()) {
                    cid.to_string()
                } else {
                    cards_state.hands[beneficiary]
                        .iter()
                        .find(|cid| {
                            set.definition(cid)
                                .is_some_and(|d| d.kind == crate::cards::CardKind::Occupation)
                        })
                        .cloned()
                        .ok_or("no occupation in hand")?
                };
            player.supply.pay(cost_good, cost_amount)?;
            let accums = accumulations.ok_or("accumulations required")?;
            *accums.entry(space).or_insert(0) += cost_amount;
            crate::cards::play(
                set,
                &mut cards_state.hands[beneficiary],
                player,
                &occ_id,
                crate::cards::CardKind::Occupation,
                round,
                0,
            )?;
            Ok(())
        }
        (_, "play_occupation_for_food") => {
            let (cost_good, cost_amount) = get_cost()?;
            if cost_good != Good::Food {
                return Err("play_occupation_for_food requires food cost".into());
            }
            let cards_state = cards.ok_or("cards state required")?;
            let set = card_set.ok_or("card set required")?;
            let occ_id: String =
                if let Some(cid) = res_payload.get("card_id").and_then(|v| v.as_str()) {
                    cid.to_string()
                } else {
                    cards_state.hands[beneficiary]
                        .iter()
                        .find(|cid| {
                            set.definition(cid)
                                .is_some_and(|d| d.kind == crate::cards::CardKind::Occupation)
                        })
                        .cloned()
                        .ok_or("no occupation in hand")?
                };
            if !cards_state.hands[beneficiary].iter().any(|c| c == &occ_id) {
                return Err("chosen occupation is not in hand".into());
            }
            player.supply.pay(Good::Food, cost_amount)?;
            crate::cards::play(
                set,
                &mut cards_state.hands[beneficiary],
                player,
                &occ_id,
                crate::cards::CardKind::Occupation,
                round,
                0,
            )?;
            Ok(())
        }
        (_, "take_building_material_from_space") => {
            let min_on_space = payload
                .get("min_on_space")
                .and_then(|v| v.as_u64())
                .unwrap_or(4) as u32;
            let candidates: Vec<Space> = payload
                .get("candidate_spaces")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            let chosen_space: Space = if let Some(s) = res_payload
                .get("space")
                .and_then(|v| serde_json::from_value::<Space>(v.clone()).ok())
            {
                s
            } else {
                *candidates
                    .first()
                    .ok_or("no qualifying building-material space")?
            };
            let (good, _) = chosen_space
                .accumulation_for(player_count)
                .ok_or("chosen space has no native good")?;
            let native = accumulations
                .as_deref()
                .and_then(|m| m.get(&chosen_space).copied())
                .unwrap_or(0);
            let extra_amt = space_extra_goods
                .as_deref()
                .and_then(|m| m.get(&chosen_space))
                .and_then(|m| m.get(&good).copied())
                .unwrap_or(0);
            if native.saturating_add(extra_amt) < min_on_space {
                return Err("chosen space below minimum building material threshold".into());
            }
            if native > 0 {
                let accums = accumulations
                    .as_deref_mut()
                    .ok_or("accumulations required")?;
                if let Some(v) = accums.get_mut(&chosen_space) {
                    *v -= 1;
                    if *v == 0 {
                        accums.remove(&chosen_space);
                    }
                }
            } else {
                let extra = space_extra_goods
                    .as_deref_mut()
                    .ok_or("space_extra_goods required")?;
                if let Some(goods) = extra.get_mut(&chosen_space) {
                    if let Some(v) = goods.get_mut(&good) {
                        *v -= 1;
                        if *v == 0 {
                            goods.remove(&good);
                        }
                    }
                    if goods.is_empty() {
                        extra.remove(&chosen_space);
                    }
                }
            }
            player.supply.gain(good, 1);
            Ok(())
        }
        (_, "pair_take_other") => {
            let other_space: Space = payload
                .get("other_space")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing other_space")?;
            if let Some(good) = payload
                .get("take_good")
                .and_then(|v| serde_json::from_value::<Good>(v.clone()).ok())
            {
                let native = accumulations
                    .as_deref()
                    .and_then(|m| m.get(&other_space).copied())
                    .unwrap_or(0);
                if native > 0 {
                    let accums = accumulations.ok_or("accumulations required")?;
                    if let Some(v) = accums.get_mut(&other_space) {
                        *v -= 1;
                        if *v == 0 {
                            accums.remove(&other_space);
                        }
                    }
                    player.supply.gain(good, 1);
                } else {
                    let extra = space_extra_goods.ok_or("space_extra_goods required")?;
                    let goods = extra
                        .get_mut(&other_space)
                        .ok_or("other space has no good")?;
                    let v = goods.get_mut(&good).ok_or("other space has no good")?;
                    if *v == 0 {
                        return Err("other space has no good".into());
                    }
                    *v -= 1;
                    if *v == 0 {
                        goods.remove(&good);
                    }
                    if goods.is_empty() {
                        extra.remove(&other_space);
                    }
                    player.supply.gain(good, 1);
                }
            } else if let Some(animal) = payload
                .get("take_animal")
                .and_then(|v| serde_json::from_value::<Animal>(v.clone()).ok())
            {
                let animal_accums = animal_accumulations
                    .as_deref_mut()
                    .ok_or("animal_accumulations required")?;
                let v = animal_accums
                    .get_mut(&other_space)
                    .ok_or("other space has no animal")?;
                if *v == 0 {
                    return Err("other space has no animal".into());
                }
                let mut test_player = player.clone();
                crate::action_timing_ops::place_received_animals_default(
                    &mut test_player,
                    animal,
                    1,
                )?;
                *player = test_player;
                *v -= 1;
                if *v == 0 {
                    animal_accums.remove(&other_space);
                }
            }
            Ok(())
        }
        (_, "animal_space_leave_one") => {
            let space: Space = payload
                .get("space")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing space")?;
            let animal: Animal = payload
                .get("animal")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing animal")?;
            let gain_food = payload
                .get("gain_food")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32;
            let gain_grain = payload
                .get("gain_grain")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32;
            if crate::field_sow_occ_ops::remove_animals_from_any_location(player, animal, 1)
                .is_err()
            {
                return Err("player does not hold the animal to leave on space".into());
            }
            let animal_accums = animal_accumulations.ok_or("animal_accumulations required")?;
            *animal_accums.entry(space).or_insert(0) += 1;
            crate::action_timing_ops::place_received_animals_default(player, animal, 1)?;
            player.supply.gain(Good::Food, gain_food);
            player.supply.gain(Good::Grain, gain_grain);
            Ok(())
        }
        (_, "discard_for_building_resource") => {
            let good: Good = payload
                .get("good")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing good")?;
            let amount = payload
                .get("amount")
                .and_then(|v| v.as_u64())
                .ok_or("after-worker optional decision missing amount")?
                as u32;
            let cards = cards.ok_or("B146 requires the card state")?;
            let hand = cards
                .hands
                .get_mut(beneficiary)
                .ok_or("B146 hand is missing")?;
            if hand.is_empty() {
                return Err("B146 requires at least 1 card in hand to discard".into());
            }
            let chosen = payload
                .get("card_id")
                .and_then(|v| v.as_str())
                .map(str::to_owned)
                .unwrap_or_else(|| hand[0].clone());
            let position = hand
                .iter()
                .position(|card| *card == chosen)
                .ok_or("B146 chosen card is not in hand")?;
            let removed = hand.remove(position);
            cards
                .discarded
                .entry(beneficiary)
                .or_default()
                .push(removed);
            player.has_discarded_from_hand = true;
            let next = player
                .supply
                .get(good)
                .checked_add(amount)
                .ok_or("resource overflow")?;
            player.supply.set(good, next);
            Ok(())
        }
        (_, "pair_move_food_gain_cattle") => {
            let other_space: Space = payload
                .get("other_space")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing other_space")?;
            let mut test_player = player.clone();
            test_player.supply.pay(Good::Food, 1)?;
            crate::action_timing_ops::place_received_animals_default(
                &mut test_player,
                Animal::Cattle,
                1,
            )?;
            *player = test_player;
            let accums = accumulations.ok_or("accumulations required")?;
            *accums.entry(other_space).or_insert(0) += 1;
            Ok(())
        }
        (_, "optional_pay_good_gain_animal") => {
            let (cost_good, cost_amount) = get_cost()?;
            let animal: Animal = payload
                .get("animal")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing animal")?;
            let animal_amount = payload
                .get("animal_amount")
                .and_then(|v| v.as_u64())
                .ok_or("after-worker optional decision missing animal_amount")?
                as u32;
            player.supply.pay(cost_good, cost_amount)?;
            // The gained animal uses the same derived placement vocabulary as
            // the other card-granted gains ([`auto_animal_plan`]): existing
            // pastures of the species, then empty unfenced stables, then the
            // pet slot, discarding any overflow (2016 Lookout; 放棄 is one of
            // the five legal destinations). The card-set bonus scan for the
            // acquisition (A153 豚持ち / B154 羊持ち) runs in
            // `Game::apply_pending_resolution`, which owns the card set.
            let plan = auto_animal_plan(player, animal, animal_amount);
            crate::engine::place_animals(player, &plan, animal_amount, &[])
                .map_err(|e| format!("animal placement failed: {e}"))?;
            Ok(())
        }
        // C168 動物捕り (Animal Catcher): pay the recorded total (printed
        // Day Laborer food returned plus 1 food per remaining harvest)
        // and gain 1 animal of each recorded species. Each animal is
        // placed with the same deterministic `auto_animal_plan`
        // vocabulary as B147, recomputed after the previous placement so
        // the three placements can never claim the same pasture/stable/
        // pet slot. The animal-acquisition bonus scan (A153 豚持ち /
        // B154 羊持ち) runs in `Game::apply_pending_resolution`, which
        // owns the card set (the B147 arrangement in pending_resume).
        (_, "c168_day_laborer_animals") => {
            let (cost_good, cost_amount) = get_cost()?;
            let animals: Vec<Animal> = payload
                .get("animals")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing animals")?;
            player.supply.pay(cost_good, cost_amount)?;
            for animal in animals {
                let plan = auto_animal_plan(player, animal, 1);
                crate::engine::place_animals(player, &plan, 1, &[])
                    .map_err(|e| format!("animal placement failed: {e}"))?;
            }
            Ok(())
        }
        // A108 キノコ探し (Mushroom Collector): the optional wood-for-food
        // exchange differs from C126 in where the paid wood goes — the
        // exchanged wood is placed back onto the USED action space (spec
        // `return_to: accumulation_space`, data/bga-card-specs/A108.json),
        // exactly like B017's `space_return_amount` handling above. The
        // exchange fires only after a wood accumulation space use, so the
        // space is always a native wood pile and the returned wood merges
        // into `public.accumulations` for the next visitor.
        ("A108", "optional_exchange") => {
            let (cost_good, cost_amount) = get_cost()?;
            let receive_good: Good = payload
                .get("receive_good")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing receive_good")?;
            let receive_amount = payload
                .get("receive_amount")
                .and_then(|v| v.as_u64())
                .ok_or("after-worker optional decision missing receive_amount")?
                as u32;
            let space: Space = payload
                .get("space")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing space")?;
            player.supply.pay(cost_good, cost_amount)?;
            let next = player
                .supply
                .get(receive_good)
                .checked_add(receive_amount)
                .ok_or("resource overflow")?;
            player.supply.set(receive_good, next);
            // The paid wood stays on the used accumulation space; a dispatch
            // path without the public map fails closed instead of silently
            // dropping the printed return (same contract as B017).
            let accums = accumulations.ok_or("A108 accumulation return requires the public map")?;
            *accums.entry(space).or_insert(0) += cost_amount;
            Ok(())
        }
        // C154 双子の研究者: pay the printed cost (1 food) to buy
        // `points` bonus points. Effect-granted points live in
        // `bonus_points`, never in `card_points` (the printed-points
        // invariant).
        ("C154", "buy_bonus_point") => {
            let (cost_good, cost_amount) = get_cost()?;
            let points = payload
                .get("points")
                .and_then(|v| v.as_u64())
                .ok_or("after-worker optional decision missing points")?
                as u32;
            player.supply.pay(cost_good, cost_amount)?;
            let next = player
                .bonus_points
                .checked_add(points as i32)
                .ok_or("point overflow")?;
            player.bonus_points = next;
            Ok(())
        }
        // A056 かご (Basket): the exchange differs from B063/C126 only in the
        // printed `return_to: accumulation_space` step — the paid 2 wood is
        // placed onto the wood accumulation space that was just used
        // (data/bga-card-specs/A056.json; contract A056-normal asserts
        // space_wood_delta +2). Forest/Copse/Grove natively accumulate wood,
        // so the return is a plain public-accumulations increment, exactly
        // like B017's space return above.
        ("A056", "optional_exchange") => {
            let (cost_good, cost_amount) = get_cost()?;
            let space: Space = payload
                .get("space")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing space")?;
            let receive_good: Good = payload
                .get("receive_good")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing receive_good")?;
            let receive_amount = payload
                .get("receive_amount")
                .and_then(|v| v.as_u64())
                .ok_or("after-worker optional decision missing receive_amount")?
                as u32;
            player.supply.pay(cost_good, cost_amount)?;
            let next = player
                .supply
                .get(receive_good)
                .checked_add(receive_amount)
                .ok_or("resource overflow")?;
            player.supply.set(receive_good, next);
            let accums = accumulations.ok_or("A056 wood return requires the public map")?;
            *accums.entry(space).or_insert(0) += cost_amount;
            Ok(())
        }
        (_, "after_fence_build_exchange") => {
            let (cost_good, cost_amount) = get_cost()?;
            let fence_amount = payload
                .get("fence_amount")
                .and_then(|v| v.as_u64())
                .and_then(|v| u32::try_from(v).ok())
                .ok_or("invalid after-worker optional fence_amount")?;
            let food_amount = payload
                .get("food_amount")
                .and_then(|v| v.as_u64())
                .and_then(|v| u32::try_from(v).ok())
                .ok_or("invalid after-worker optional food_amount")?;
            let points = payload
                .get("points")
                .and_then(|v| v.as_i64())
                .and_then(|v| i32::try_from(v).ok())
                .ok_or("invalid after-worker optional points")?;
            if cost_good != Good::Wood {
                return Err("after-fence-build exchange requires wood".into());
            }
            let mut supply = player.supply.clone();
            supply.pay(Good::Wood, cost_amount)?;
            supply.food = supply
                .food
                .checked_add(food_amount)
                .ok_or("food overflow")?;
            let bonus = player
                .bonus_points
                .checked_add(points)
                .ok_or("bonus_points overflow")?;
            player.pay_fence_materials(fence_amount)?;
            player.supply = supply;
            player.bonus_points = bonus;
            Ok(())
        }
        ("B123", "optional_stone_per_room") => {
            let (cost_good, cost_amount) = get_cost()?;
            let rooms = payload
                .get("receive_amount")
                .and_then(|v| v.as_u64())
                .ok_or("B123 optional decision missing receive_amount")?
                as u32;
            player.supply.pay(cost_good, cost_amount)?;
            let next = player
                .supply
                .get(Good::Stone)
                .checked_add(rooms)
                .ok_or("resource overflow")?;
            player.supply.set(Good::Stone, next);
            Ok(())
        }
        ("B127", "optional_family_growth") => {
            let round = payload
                .get("round")
                .and_then(|v| v.as_u64())
                .and_then(|v| u8::try_from(v).ok())
                .ok_or("B127 optional decision missing round")?;
            if !crate::on_play_immediate_batch_ops::apply_b127_lothario(player, round) {
                return Err("B127 family growth exchange cannot be applied".into());
            }
            Ok(())
        }
        ("B109", "optional_food_per_occupation") => {
            let (cost_good, cost_amount) = get_cost()?;
            let food_gain = payload
                .get("food_gain")
                .and_then(|v| v.as_u64())
                .ok_or("after-worker optional decision missing food_gain")?
                as u32;
            player.supply.pay(cost_good, cost_amount)?;
            let next_food = player
                .supply
                .get(Good::Food)
                .checked_add(food_gain)
                .ok_or("resource overflow")?;
            player.supply.set(Good::Food, next_food);
            Ok(())
        }
        ("C082", "optional_multi_exchange") => {
            let (cost_good, cost_amount) = get_cost()?;
            let gains: Vec<(Good, u32)> = payload
                .get("gains")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing gains")?;
            player.supply.pay(cost_good, cost_amount)?;
            for (good, amount) in gains {
                let next = player
                    .supply
                    .get(good)
                    .checked_add(amount)
                    .ok_or("resource overflow")?;
                player.supply.set(good, next);
            }
            Ok(())
        }
        ("A138", "optional_food_per_person_and_good") => {
            let (cost_good, cost_amount) = get_cost()?;
            let food_per_person = payload
                .get("food_per_person")
                .and_then(|v| v.as_u64())
                .ok_or("after-worker optional decision missing food_per_person")?
                as u32;
            let bonus_good: Good = payload
                .get("bonus_good")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing bonus_good")?;
            let bonus_amount = payload
                .get("bonus_amount")
                .and_then(|v| v.as_u64())
                .ok_or("after-worker optional decision missing bonus_amount")?
                as u32;
            player.supply.pay(cost_good, cost_amount)?;
            let food_gain = u32::from(player.family)
                .checked_mul(food_per_person)
                .ok_or("resource overflow")?;
            let next_food = player
                .supply
                .get(Good::Food)
                .checked_add(food_gain)
                .ok_or("resource overflow")?;
            player.supply.set(Good::Food, next_food);
            let next_bonus = player
                .supply
                .get(bonus_good)
                .checked_add(bonus_amount)
                .ok_or("resource overflow")?;
            player.supply.set(bonus_good, next_bonus);
            Ok(())
        }
        _ => Err(format!(
            "unknown after-worker optional effect: card {card} action {action}"
        )),
    }
}
