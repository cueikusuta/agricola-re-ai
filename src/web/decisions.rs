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
        let sites: Vec<u64> = payload["build_sites"]
            .as_array()
            .and_then(|sites| {
                sites
                    .iter()
                    .map(|site| site.as_u64())
                    .collect::<Option<Vec<u64>>>()
            })
            .unwrap_or_default();
        for site in sites {
            options.push(json!({"choice":"build_room","site":site}));
        }
    }
    if payload["can_renovate"] == true {
        options.push(json!({"choice":"renovate"}));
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
    let offered = offer["options"]
        .as_array()
        .is_some_and(|options| {
            options.iter().any(|option| {
                option["choice"] == choice
                    && option.get("site").and_then(Value::as_u64) == site
            })
        });
    if !offered {
        return Err("提示された選択ではありません。".into());
    }
    let mut payload = json!({"choice":choice});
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
