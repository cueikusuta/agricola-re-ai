"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, drive, finishHarvestApi, idleAction, loadSaveText, playMinor, playOccupation, start,
} = require("./support/verify-batch2.cjs");

const HARVEST_ROUNDS = [4, 7, 9, 11, 13, 14];
const FEEDING_PRIORITIES = [
  "stored_food", "joinery", "pottery", "basketry", "vegetables",
  "grain", "sheep", "boar", "cattle",
];

const total = xs => xs.reduce((a, b) => a + b, 0);

test("A027: Oven Site offers the optional Clay/Stone Oven build for 1 clay and 1 stone", {
  timeout: 180000,
}, async t => {
  const setup = {
    id: "E2E_SETUP_A027", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 5}},
      {OnPlayGain: {good: "clay", amount: 12}},
      {OnPlayGain: {good: "reed", amount: 4}},
      {OnPlayGain: {good: "stone", amount: 4}},
      {OnPlayGain: {good: "food", amount: 24}},
      {OnPlayGainAnimal: {animal: "sheep", amount: 2}},
    ],
  };
  const ctx = await start(t, {
    cardIds: ["A027", "B022", "E125", "E2E_SETUP_A027"],
    definitions: {E2E_SETUP_A027: setup},
  });
  const {page, api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A027");
  view = await drive(api, view,
    v => v.legal.includes("major_improvement") && !v.decision && !v.harvest,
    v => idleAction(v));
  view = await api("/api/play",
    {space: "major_improvement", detail: {Buy: {improvement: "fireplace2", instant_bake: 0}}});
  view = await drive(api, view,
    v => v.legal.includes("major_improvement") && !v.decision && !v.harvest,
    v => idleAction(v));
  view = await api("/api/play", {
    space: "major_improvement",
    detail: {BuyWithMode: {improvement: "hearth4", instant_baking: [], mode: "Pay"}},
  });
  assert.deepEqual(view.public.players[0].improvements, ["fireplace2", "hearth4"]);

  view = await drive(api, view,
    v => v.legal.includes("farm_expansion") &&
      (v.detail_hints?.farm_expansion?.room_cells ?? []).length > 0 && !v.decision && !v.harvest,
    v => idleAction(v));
  const roomCell = view.detail_hints.farm_expansion.room_cells[0];
  view = await api("/api/play", {
    space: "farm_expansion",
    detail: {Build: {rooms: [roomCell], stables: []}},
  });

  const readyForBoost = v => {
    const p = v.public;
    return !v.decision && !v.harvest && p.active_player === 0 &&
      HARVEST_ROUNDS.includes(p.round) &&
      total(p.workers_placed) === 0 &&
      v.legal.includes("family_growth_with_room") &&
      v.legal.includes("lessons") &&
      v.legal.includes("meeting_place") &&
      (v.hand ?? []).includes("B022") && (v.hand ?? []).includes("E125") &&
      (v.hand ?? []).includes("A027");
  };
  for (let step = 0; step < 200 && !readyForBoost(view); step++) {
    if (view.harvest) { view = await finishHarvestApi(api, view); continue; }
    assert.equal(view.decision, null, "the setup deck offers no auxiliary decisions");
    assert.equal(view.public.finished, false, "the game must not end before the target round");
    const action = idleAction(view, ["meeting_place", "lessons", "family_growth_with_room"]);
    assert.ok(action, `a legal setup placement exists at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(readyForBoost(view),
    "reach a harvest round start with room and Lessons for the extra-worker plays");
  const boostRound = view.public.round;
  const quotaBefore = [...view.public.work_quota];
  view = await api("/api/play", {
    space: "family_growth_with_room",
    detail: {GrowWithMinor: {card_id: "B022"}},
  });
  assert.ok(view.public.players[0].played_cards.includes("B022"));
  assert.equal(view.public.players[0].family, 3);
  assert.equal(view.public.work_quota[0], quotaBefore[0] + 1,
    "B022 grants the human one same-round placement");
  assert.equal(view.public.work_quota[1], quotaBefore[1],
    "B022 leaves the opponent quota unchanged");
  assert.ok(JSON.stringify(view.public.temporary_workers ?? {}).includes("B022"),
    "B022 records its temporary worker");
  view = await api("/api/play", {
    space: "lessons",
    detail: {PlayOccupationChoice: {card_id: "E125", option: 0}},
  });
  assert.ok(view.public.players[0].played_cards.includes("E125"));
  assert.equal(view.public.work_quota[0], quotaBefore[0] + 2,
    "E125 adds a second same-round placement without changing the family quota base");
  assert.equal(view.public.work_quota[1], quotaBefore[1]);
  assert.equal(view.public.round, boostRound, "both extra-worker plays stay in the same round");
  assert.ok(view.public.work_quota[0] > view.public.work_quota[1],
    "the human has more placements than the opponent for the final harvest action");

  const readyForFinalPlacement = v => {
    const p = v.public;
    return !v.decision && !v.harvest && p.active_player === 0 &&
      HARVEST_ROUNDS.includes(p.round) &&
      total(p.workers_placed) + 1 === total(p.work_quota) &&
      v.legal.includes("meeting_place") && (v.hand ?? []).includes("A027");
  };
  for (let step = 0; step < 200 && !readyForFinalPlacement(view); step++) {
    if (view.harvest) { view = await finishHarvestApi(api, view); continue; }
    assert.equal(view.decision, null, "the setup deck offers no auxiliary decisions");
    assert.equal(view.public.finished, false, "the game must not end before the final placement");
    const action = idleAction(view, ["meeting_place"]);
    assert.ok(action, `a legal placement exists at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(readyForFinalPlacement(view),
    "reach a harvest round where Meeting Place is the final worker placement");
  const fixture = (await api("/api/save", {})).save_text;

  const finishManuallyFedHarvest = async current => {
    let sawFeeding = false;
    let sawBreeding = false;
    let guard = 0;
    while (current.harvest) {
      assert.ok(guard++ < 12, "harvest completes within its phases");
      if (current.harvest.phase === "feeding") {
        sawFeeding = true;
        current = await api("/api/harvest", {
          feeding: {priorities: FEEDING_PRIORITIES, preserve_pairs_first: true, extra_crafting: []},
        });
      } else if (current.harvest.phase === "breeding") {
        sawBreeding = true;
        current = await api("/api/harvest", {breeding: {births: []}});
      } else {
        throw new Error(`unexpected harvest phase ${current.harvest.phase}`);
      }
    }
    return {view: current, sawFeeding, sawBreeding};
  };

  // Accept branch: play A027 as the final worker placement of a harvest round,
  // build the Clay Oven, and continue through feeding and breeding.
  let loaded = await loadSaveText(ctx, fixture);
  assert.ok(readyForFinalPlacement(loaded), "loaded fixture is ready for the final placement");
  const before = loaded.public.players[0];
  const played = await playMinor(ctx, "A027");
  assert.ok(played.decision, "A027 must offer the optional oven build decision");
  assert.equal(played.decision.type, "a027_oven_build");
  const offeredOvens = played.decision.options.map(option => option.improvement_id);
  assert.ok(offeredOvens.length > 0, "at least one payable oven is offered");
  assert.ok(offeredOvens.every(id => id === "clay_oven" || id === "stone_oven"));
  const chosenId = offeredOvens.includes("clay_oven") ? "clay_oven" : "stone_oven";
  const acceptLabel = chosenId === "clay_oven" ? "レンガ暖炉" : "石の暖炉";
  await ctx.reload();
  const missing = await page.request.post(new URL("/api/decision", BASE).href, {
    data: {decision_id: played.decision.decision_id},
  });
  assert.equal(missing.ok(), false, "a missing improvement value is rejected");
  const unoffered = await page.request.post(new URL("/api/decision", BASE).href, {
    data: {decision_id: played.decision.decision_id, improvement: "well"},
  });
  assert.equal(unoffered.ok(), false, "an unoffered oven is rejected");
  const acceptButton = page.locator("#actions button", {hasText: acceptLabel});
  await acceptButton.waitFor({state: "visible"});
  const accepted = await ctx.uiPost("/api/decision", () => acceptButton.click());
  assert.equal(accepted.ok, true, accepted.text);
  assert.equal(accepted.view.decision, null);
  assert.ok(accepted.view.harvest, "the final placement opens the harvest after A027 resolves");

  const rejectedSave = await page.request.post(new URL("/api/save", BASE).href, {data: {}});
  assert.equal(rejectedSave.ok(), false,
    "saving is blocked while the harvest after the A027 decision is still pending");
  await ctx.reload();
  const reloaded = await page.evaluate(() => state);
  assert.equal(reloaded.decision, null);
  const targetRound = reloaded.public.round;
  const acceptedHarvest = await finishManuallyFedHarvest(reloaded);
  assert.equal(acceptedHarvest.sawFeeding, true, "the harvest feeding phase is resolved manually");
  assert.equal(acceptedHarvest.sawBreeding, true, "the two sheep reach the breeding phase");
  const afterAccept = acceptedHarvest.view.public.players[0];
  assert.ok(afterAccept.improvements.includes(chosenId), "the chosen oven is built");
  assert.equal(afterAccept.improvements.filter(id => id === chosenId).length, 1,
    "the chosen oven is built exactly once");
  assert.equal(afterAccept.supply.clay, before.supply.clay - 1, "1 clay is paid for the oven");
  assert.equal(afterAccept.supply.stone, before.supply.stone - 1, "1 stone is paid for the oven");
  assert.equal(afterAccept.supply.wood, before.supply.wood + 2,
    "A027 gains 2 wood when it is played");
  assert.ok(acceptedHarvest.view.public.round > targetRound ||
    acceptedHarvest.view.public.finished, "the round advances after harvest completes");
  const finishedSave = (await api("/api/save", {})).save_text;
  const restoredFinished = await loadSaveText(ctx, finishedSave);
  assert.equal(restoredFinished.public.players[0].improvements.filter(id => id === chosenId).length,
    1, "restoring the completed harvest does not repeat the oven build");
  assert.equal(restoredFinished.public.players[0].supply.clay, afterAccept.supply.clay);
  assert.equal(restoredFinished.public.players[0].supply.stone, afterAccept.supply.stone);

  // Decline branch: the same final placement can decline the oven build and
  // still completes the harvest.
  loaded = await loadSaveText(ctx, fixture);
  const beforeDecline = loaded.public.players[0];
  const declinedPlay = await playMinor(ctx, "A027");
  assert.ok(declinedPlay.decision, "the loaded fixture offers the same A027 decision");
  await ctx.reload();
  const declineButton = page.locator("#actions button", {hasText: "建設しない"});
  await declineButton.waitFor({state: "visible"});
  const declined = await ctx.uiPost("/api/decision", () => declineButton.click());
  assert.equal(declined.ok, true, declined.text);
  assert.equal(declined.view.decision, null);
  assert.ok(declined.view.harvest, "declining still continues to the harvest");
  const declinedHarvest = await finishManuallyFedHarvest(declined.view);
  assert.equal(declinedHarvest.sawFeeding, true);
  assert.equal(declinedHarvest.sawBreeding, true);
  assert.equal(declinedHarvest.view.decision, null);
  const afterDecline = declinedHarvest.view.public.players[0];
  assert.deepEqual(afterDecline.improvements, beforeDecline.improvements,
    "declining builds no oven");
  assert.equal(afterDecline.supply.clay, beforeDecline.supply.clay,
    "declining spends no clay");
  assert.equal(afterDecline.supply.stone, beforeDecline.supply.stone,
    "declining spends no stone");
  assert.equal(afterDecline.supply.wood, beforeDecline.supply.wood + 2,
    "declining still keeps the 2 wood gained from playing A027");
  await page.waitForFunction(() => !busy);
  assert.deepEqual(errors, []);
});
