with open('src/model.rs', 'r') as f:
    content = f.read()

# Find the section and replace it
idx = content.find('move_from_farmland_or_gain_food')
if idx >= 0:
    # Find the start of this arm (the "// E010" comment)
    arm_start = content.rfind('// E010', 0, idx)
    if arm_start < 0:
        arm_start = idx - 200
    
    # Find the end of this arm (the "Ok(())" before "_ =>")
    arm_end = content.find('Ok(())\n                        }', idx)
    if arm_end < 0:
        arm_end = content.find('Ok(())', idx)
    if arm_end < 0:
        arm_end = idx + 300
    
    # Find the "_ =>" after this arm
    next_arm = content.find('_ => {', arm_end)
    if next_arm < 0:
        next_arm = arm_end + 100
    
    # Include up to "_ => {"
    old_text = content[arm_start:next_arm + 8]
    
    new_text = '''                        // E010 麦わら帽子: move from farmland or gain food
                        Some("move_from_farmland_or_gain_food") => {
                            let card_owner = kind_payload
                                .get("card_owner")
                                .and_then(|v| v.as_u64())
                                .unwrap_or(pending.player as u64)
                                as usize;
                            let or_gain_food = kind_payload
                                .get("or_gain_food")
                                .and_then(|v| v.as_u64())
                                .unwrap_or(0) as u32;

                            // The resolution should contain the choice: either "move" with target_space and action_detail,
                            // or "gain_food" to just gain the food.
                            let choice_type = resolution_payload
                                .get("choice")
                                .and_then(|v| v.as_str())
                                .ok_or("E010 resolution missing choice")?;

                            match choice_type {
                                "gain_food" => {
                                    let player = &mut self.public.players[card_owner];
                                    player.supply.gain(Good::Food, or_gain_food);
                                }
                                "move" => {
                                    let target_space = resolution_payload
                                        .get("target_space")
                                        .and_then(|v| serde_json::from_value::<Space>(v.clone()).ok())
                                        .ok_or("E010 resolution missing target_space for move")?;
                                    let action_detail = resolution_payload
                                        .get("action_detail")
                                        .cloned()
                                        .ok_or("E010 resolution missing action_detail for move")?;
                                    
                                    // Find and vacate the Farmland space
                                    if let Some(history) = self.public.worker_space_history.get_mut(&card_owner) {
                                        if let Some(pos) = history.iter().position(|&s| s == Space::Farmland) {
                                            history.remove(pos);
                                        }
                                    }
                                    if let Some(count) = self.public.space_occupants.get_mut(&Space::Farmland) {
                                        *count = count.saturating_sub(1);
                                        if *count == 0 {
                                            self.public.space_occupants.remove(&Space::Farmland);
                                            self.public.space_occupant_owner.remove(&Space::Farmland);
                                        }
                                    }
                                    
                                    // Execute the chosen action on the target space
                                    let action = crate::engine::Action {
                                        space: target_space,
                                        detail: serde_json::from_value(action_detail)
                                            .map_err(|e| format!("invalid E010 action detail: {e}"))?,
                                    };
                                    
                                    // Execute the action on a probe
                                    let mut probe = self.clone();
                                    probe
                                        .execute_work(card_owner, &action)
                                        .map_err(|e| format!("E010 granted action failed: {e}"))?;
                                    *self = probe;
                                }
                                _ => return Err("E010 resolution invalid choice".into()),
                            }
                            Ok(())
                        }
                        _ => {'''
    
    if old_text in content:
        content = content.replace(old_text, new_text)
        with open('src/model.rs', 'w') as f:
            f.write(content)
        print("Success!")
    else:
        print("Old text still not found exactly")
        print(f"Old text length: {len(old_text)}")
        print("First 200 chars of old_text:")
        print(repr(old_text[:200]))
else:
    print("Section not found")
