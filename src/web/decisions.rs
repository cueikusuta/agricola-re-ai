use super::{check_construction_id, Improvement, PendingDecision, PendingKind, PendingResolution};
use serde_json::{json, Value};

pub(super) fn c060_payload(pending: &PendingDecision) -> Option<&Value> {
    if pending.player != 0 {
        return None;
    }
    let PendingKind::Custom {
        source_card,
        payload,
    } = &pending.kind
    else {
        return None;
    };
    if source_card != "C060"
        || payload.get("type").and_then(Value::as_str) != Some("c060_before_bake_build")
    {
        return None;
    }
    Some(payload)
}

pub(super) fn c060_before_bake_offer(pending: &PendingDecision) -> Option<Value> {
    let payload = c060_payload(pending)?;
    let options: Vec<Improvement> = serde_json::from_value(payload.get("options")?.clone()).ok()?;
    let options: Vec<&str> = options
        .iter()
        .filter_map(|improvement| match improvement {
            Improvement::ClayOven => Some("clay_oven"),
            Improvement::StoneOven => Some("stone_oven"),
            _ => None,
        })
        .collect();
    Some(json!({
        "type": "c060_before_bake_build",
        "decision_id": pending.id,
        "source_card": "C060",
        "options": options,
    }))
}

pub(super) fn c060_answer(
    input: &Value,
    pending: Option<&PendingDecision>,
) -> Result<Option<PendingResolution>, String> {
    let Some(build) = input.get("c060_build") else {
        return Ok(None);
    };
    let wrong_offer = "現在の陶工の小窯の選択ではありません。";
    let pending = pending.ok_or(wrong_offer)?;
    if input.get("decision_id").and_then(Value::as_u64) != Some(pending.id) {
        return Err(wrong_offer.into());
    }
    let offer = c060_before_bake_offer(pending).ok_or(wrong_offer)?;
    if !build.is_null()
        && !offer["options"]
            .as_array()
            .is_some_and(|options| options.contains(build))
    {
        return Err("陶工の小窯で建てる窯を指定してください。".into());
    }
    Ok(Some(PendingResolution::Custom {
        payload: json!({ "build": build }),
    }))
}

pub(super) fn c138_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 || !pending.is_c138_day_laborer_offer() {
        return None;
    }
    let PendingKind::Custom { payload, .. } = &pending.kind else {
        return None;
    };
    let mut options = Vec::new();
    for (choice, flag, amount, cost) in [
        ("sheep", "can_sheep", "sheep_amount", None),
        ("grain", "can_grain", "grain_amount", None),
        ("buy_boar", "can_boar", "", Some("boar_food")),
        ("buy_cattle", "can_cattle", "", Some("cattle_food")),
    ] {
        if payload[flag] == true {
            let amount = if amount.is_empty() {
                1
            } else {
                payload[amount].as_u64()?
            };
            let food = match cost {
                Some(key) => payload[key].as_u64()?,
                None => 0,
            };
            options.push(json!({"choice":choice,"amount":amount,"food":food}));
        }
    }
    Some(json!({
        "type":"c138_day_laborer_choice",
        "decision_id":id,
        "options":options,
    }))
}

pub(super) fn b087_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 || !pending.is_b087_build_or_renovate_offer() {
        return None;
    }
    let PendingKind::Custom { payload, .. } = &pending.kind else {
        return None;
    };
    let mut options = Vec::new();
    if payload["can_build_room"] == true {
        if let Some(build_options) = payload["build_options"].as_array() {
            // New offers carry the exact canonical tuples. Do not take the
            // Cartesian product of sites and payments: affordability can differ
            // by site when E123 and B145 are combined.
            for option in build_options {
                let Some(site) = option.get("site").and_then(Value::as_u64) else {
                    continue;
                };
                let Some(payment) = option.get("payment").and_then(Value::as_str) else {
                    continue;
                };
                options.push(json!({"choice":"build_room","site":site,"payment":payment}));
            }
        }
        // Older payloads did not record which payment belongs to which site.
        // Never invent a Cartesian product of those legacy lists; new engine
        // offers always carry exact build_options.
    }
    if payload["can_renovate"] == true {
        let pays: Vec<&str> = payload["renovate_payments"]
            .as_array()
            .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
            .unwrap_or_else(|| vec!["ordinary"]);
        for p in pays {
            options.push(json!({"choice":"renovate","payment":p}));
        }
    }
    Some(json!({
        "type":"b087_build_or_renovate",
        "decision_id":id,
        "options":options,
    }))
}

pub(super) fn b087_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    let offer = b087_offer(pending, id).ok_or("現在の日雇い農夫の選択ではありません。")?;
    let choice = input["choice"]
        .as_str()
        .ok_or("部屋を建てるか、改築するか、辞退してください。")?;
    if choice == "none" {
        return Ok(PendingResolution::Custom {
            payload: json!({"choice":"none"}),
        });
    }
    let site = input.get("site").and_then(Value::as_u64);
    let payment = input
        .get("payment")
        .and_then(Value::as_str)
        .unwrap_or("ordinary");
    let offered = offer["options"].as_array().is_some_and(|options| {
        options.iter().any(|option| {
            option["choice"] == choice
                && option.get("site").and_then(Value::as_u64) == site
                && option
                    .get("payment")
                    .and_then(Value::as_str)
                    .unwrap_or("ordinary")
                    == payment
        })
    });
    if !offered {
        return Err("提示された選択ではありません。".into());
    }
    let mut payload = json!({"choice":choice,"payment":payment});
    if let Some(site) = site {
        payload["site"] = json!(site);
    }
    Ok(PendingResolution::Custom { payload })
}

pub(super) fn c138_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    let offer = c138_offer(pending, id).ok_or("現在の日雇いの選択ではありません。")?;
    let choice = input["choice"]
        .as_str()
        .ok_or("品物を選ぶか、辞退してください。")?;
    if choice != "none"
        && !offer["options"]
            .as_array()
            .is_some_and(|options| options.iter().any(|option| option["choice"] == choice))
    {
        return Err("提示された選択ではありません。".into());
    }
    Ok(PendingResolution::Custom {
        payload: json!({"choice":choice}),
    })
}

/// E146 転売人: expose the frozen printed-cost components to the Web client.
/// The engine has already consumed the once-per-game use when this decision
/// is created, so accepting and declining are both explicit, final answers.
pub(super) fn e146_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 {
        return None;
    }
    let PendingKind::AfterImprovementPrintedCostGain {
        source_card,
        improvement,
        gains,
    } = &pending.kind
    else {
        return None;
    };
    if source_card != "E146"
        || gains.is_empty()
        || pending.context.get("type").and_then(Value::as_str)
            != Some("after_improvement_printed_cost_gain")
    {
        return None;
    }
    Some(json!({
        "type": "e146_printed_cost_gain",
        "decision_id": id,
        "player": 0,
        "source_card": source_card,
        "improvement": improvement,
        "gains": gains,
    }))
}

pub(super) fn e146_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    let wrong_offer = "現在の転売人の選択ではありません。";
    check_construction_id(input, id).map_err(|_| wrong_offer.to_string())?;
    if !input
        .as_object()
        .is_some_and(|fields| fields.len() == 2 && fields.contains_key("e146_accept"))
    {
        return Err(wrong_offer.into());
    }
    e146_offer(pending, id).ok_or(wrong_offer)?;
    let confirmed = input["e146_accept"]
        .as_bool()
        .ok_or("印刷コストを得るか辞退してください。")?;
    Ok(PendingResolution::AfterImprovementPrintedCostGain { confirmed })
}

pub(super) fn e082_offer(pending: &PendingDecision, id: u64) -> Option<Value> {
    if pending.player != 0 || !pending.is_e082_exchange_offer() {
        return None;
    }
    let PendingKind::Custom { payload, .. } = &pending.kind else {
        return None;
    };
    let options = payload.get("options")?.as_array()?.clone();
    Some(json!({
        "type": "e082_exchange",
        "decision_id": id,
        "source_card": "E082",
        "player": 0,
        "options": options,
    }))
}

pub(super) fn e082_choice(
    input: &Value,
    pending: &PendingDecision,
) -> Result<PendingResolution, String> {
    if !input
        .as_object()
        .is_some_and(|object| object.len() == 2 && object.contains_key("option_index"))
    {
        return Err("交換する資材を選ぶか、辞退してください。".into());
    }
    let offer =
        e082_offer(pending, pending.id).ok_or("現在の不当利得の交換選択ではありません。")?;
    let options = offer["options"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let option_index = match input.get("option_index") {
        Some(Value::Null) => None,
        Some(value) => Some(
            value
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .ok_or("交換する資材を選んでください。")?,
        ),
        None => return Err("交換する資材を選ぶか、辞退してください。".into()),
    };
    match option_index {
        None => Ok(PendingResolution::Custom {
            payload: json!({"give": null}),
        }),
        Some(index) => {
            let option = options
                .get(index)
                .ok_or("提示された交換を選んでください。")?;
            Ok(PendingResolution::Custom {
                payload: json!({
                    "give": option["give"],
                    "receive": option["receive"],
                }),
            })
        }
    }
}

pub(super) fn e082_answer(
    input: &Value,
    pending: &PendingDecision,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    e082_choice(input, pending)
}
