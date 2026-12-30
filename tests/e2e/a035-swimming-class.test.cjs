"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, finishHarvestApi, idleAction, loadSaveText, playMinor, playOccupation, start,
} = require("./support/verify-batch2.cjs");

const HARVEST_ROUNDS = [4, 7, 9, 11, 13, 14];
const FEEDING_PRIORITIES = [
  "stored_food", "joinery", "pottery", "basketry", "vegetables",
  "grain", "sheep", "boar", "cattle",
];

const total = xs => xs.reduce((a, b) => a + b, 0);

test("A035: Swimming Class scores 2 bonus points for a newborn returned from Fishing", {
  timeout: 240000,
}, async t => {
  const setup = {
    id: "E2E_SETUP_A035", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 10}},
      {OnPlayGain: {good: "clay", amount: 6}},
      {OnPlayGain: {good: "reed", amount: 6}},
      {OnPlayGain: {good: "stone", amount: 6}},
      {OnPlayGain: {good: "food", amount: 30}},
      {OnPlayGainAnimal: {animal: "sheep", amount: 2}},
    ],
  };
  // D092 Child Ombudsman is a standard occupation: from round 5 onward, after
  // any own worker action, the owner may grow their family for -2 bonus
  // points when an empty room is available. Using it on the final Fishing
  // placement of a harvest round creates the real placement.newborn@1
  // attribution A035 scores.
  const ctx = await start(t, {
    cardIds: ["A035", "D092", "B022", "E125", "E2E_SETUP_A035"],
    definitions: {E2E_SETUP_A035: setup},
  });
  const {page, errors, api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A035");
  view = await idleUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  const foodBeforeA035 = view.public.players[0].supply.food;
  view = await playMinor(ctx, "A035");
  assert.ok(view.public.players[0].played_cards.includes("A035"));
  assert.equal(view.public.players[0].supply.food, foodBeforeA035 - 1,
    "A035 pays its 1 food play cost");

  for (let built = 0; built < 2; built++) {
    view = await idleUntil(api, view, v => {
      const rooms = v.detail_hints?.farm_expansion?.room_cells ?? [];
      return v.legal.includes("farm_expansion") && rooms.length > 0 && !v.decision;
    });
    const roomCell = view.detail_hints.farm_expansion.room_cells[0];
    view = await api("/api/play", {
      space: "farm_expansion",
      detail: {Build: {rooms: [roomCell], stables: []}},
    });
  }
  assert.equal(view.public.players[0].farm.filter(c => c.tile === "Room" || (c.tile && c.tile.Room)).length, 4);

  // Wait for round 5+ so D092 can offer growth; play it at Lessons.
  view = await idleUntil(api, view, v =>
    v.public.round >= 5 && v.legal.includes("lessons") && !v.decision);
  view = await playOccupation(ctx, "D092", "lessons");
  assert.ok(view.public.players[0].played_cards.includes("D092"));

  const readyForBoost = v => {
    const p = v.public;
    return !v.decision && !v.harvest && p.active_player === 0 &&
      p.round >= 5 && HARVEST_ROUNDS.includes(p.round) &&
      total(p.workers_placed) === 0 &&
      v.legal.includes("meeting_place") &&
      v.legal.includes("lessons") &&
      v.legal.includes("fishing") &&
      (v.hand ?? []).includes("B022") && (v.hand ?? []).includes("E125");
  };
  for (let step = 0; step < 300 && !readyForBoost(view); step++) {
    if (view.harvest) { view = await finishHarvestApi(api, view); continue; }
    if (view.decision) {
      assert.equal(view.decision.type, "a168_d092_growth");
      view = await api("/api/decision", {decision_id: view.decision.decision_id, confirmed: false});
      continue;
    }
    if (view.public.finished) throw new Error("game finished before the boost round");
    const action = idleAction(view, ["fishing", "lessons", "meeting_place"]);
    assert.ok(action, `no idle action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(readyForBoost(view),
    "reach a harvest round start with Meeting Place, Lessons and Fishing available");
  // Probe D092's -2 bonus point cost on a non-Fishing action so A035 cannot
  // offset it, then restore the exact fixture before the boost sequence.
  const preCostProbe = (await api("/api/save", {})).save_text;
  const probeAction = idleAction(view, ["fishing", "meeting_place", "lessons"]);
  assert.ok(probeAction, "a non-Fishing action is available to probe D092's cost");
  const probeBonus = view.public.players[0].bonus_points ?? 0;
  let probe = await api("/api/play", {space: probeAction[0], detail: probeAction[1] ?? "None"});
  assert.equal(probe.decision?.type, "a168_d092_growth",
    "D092 follows a non-Fishing worker action");
  assert.equal(probe.decision?.source_card, "D092");
  probe = await api("/api/decision", {decision_id: probe.decision.decision_id, confirmed: true});
  assert.equal(probe.public.players[0].bonus_points ?? 0, probeBonus - 2,
    "D092 charges its 2 bonus point cost on acceptance independently of A035");
  view = await loadSaveText(ctx, preCostProbe);
  assert.ok(readyForBoost(view), "the pre-probe fixture restores the boost round");
  const boostRound = view.public.round;
  const quotaBefore = [...view.public.work_quota];
  view = await api("/api/play", {
    space: "meeting_place",
    detail: {PlayMinor: {card_id: "B022"}},
  });
  assert.ok(view.public.players[0].played_cards.includes("B022"));
  assert.equal(view.public.players[0].family, 2, "B022 adds a temporary person without family growth");
  assert.equal(view.public.work_quota[0], quotaBefore[0] + 1,
    "B022 grants the human one same-round placement");
  assert.equal(view.public.work_quota[1], quotaBefore[1],
    "B022 leaves the opponent quota unchanged");
  assert.ok(JSON.stringify(view.public.temporary_workers ?? {}).includes("B022"),
    "B022 records its temporary worker");
  while (view.decision) {
    assert.equal(view.decision.type, "a168_d092_growth");
    view = await api("/api/decision", {decision_id: view.decision.decision_id, confirmed: false});
  }
  view = await api("/api/play", {
    space: "lessons",
    detail: {PlayOccupationChoice: {card_id: "E125", option: 0}},
  });
  assert.ok(view.public.players[0].played_cards.includes("E125"));
  assert.equal(view.public.work_quota[0], quotaBefore[0] + 2,
    "E125 adds a second same-round placement");
  assert.equal(view.public.work_quota[1], quotaBefore[1]);
  assert.equal(view.public.round, boostRound, "both extra-worker plays stay in the same round");
  assert.ok(view.public.work_quota[0] > view.public.work_quota[1],
    "the human has more placements than the opponent for the final harvest action");
  assert.equal(view.public.players[0].family, 2,
    "D092 can still grow the family without exceeding the five-person supply");
  assert.equal(view.public.players[0].farm.filter(c => c.tile === "Room" || (c.tile && c.tile.Room)).length, 4);
  assert.ok(view.public.players[0].family < 4, "one empty room remains for the D092 growth on Fishing");

  const readyForFinalPlacement = v => {
    const p = v.public;
    return !v.decision && !v.harvest && p.active_player === 0 &&
      p.round >= 5 && HARVEST_ROUNDS.includes(p.round) &&
      total(p.workers_placed) + 1 === total(p.work_quota) &&
      v.legal.includes("fishing");
  };
  // Move to a human Fishing placement that is the final worker placement of a
  // harvest round, declining every earlier D092 offer.
  for (let step = 0; step < 300 && !readyForFinalPlacement(view); step++) {
    if (view.harvest) { view = await finishHarvestApi(api, view); continue; }
    if (view.decision) {
      assert.equal(view.decision.type, "a168_d092_growth");
      view = await api("/api/decision", {decision_id: view.decision.decision_id, confirmed: false});
      continue;
    }
    if (view.public.finished) throw new Error("game finished before the target Fishing placement");
    const action = idleAction(view, ["fishing"]);
    assert.ok(action, `no idle action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(readyForFinalPlacement(view),
    "reach a harvest round where Fishing is the final worker placement");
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

  async function playFishingViaUi() {
    await ctx.openSpace("fishing");
    return ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  }

  // Accept branch: grow the family on the final Fishing placement, settle
  // the harvest manually, and verify the newborn scores 2 points when the
  // Fishing workers return home.
  let loaded = await loadSaveText(ctx, fixture);
  assert.ok(readyForFinalPlacement(loaded), "loaded fixture is ready for the final Fishing placement");
  const fishingTurn = await playFishingViaUi();
  assert.equal(fishingTurn.ok, true, fishingTurn.text);
  assert.ok(fishingTurn.view.decision, "D092 offers the optional growth on Fishing");
  assert.equal(fishingTurn.view.decision.type, "a168_d092_growth");
  assert.equal(fishingTurn.view.decision.source_card, "D092");
  const beforeGrowth = fishingTurn.view.public.players[0];
  await ctx.reload();
  const accept = page.locator("#a168D092Accept");
  await accept.waitFor({state: "visible"});
  const grownResult = await ctx.uiPost("/api/decision", () => accept.click());
  assert.equal(grownResult.ok, true, grownResult.text);
  assert.equal(grownResult.view.decision, null);
  assert.ok(grownResult.view.harvest, "the final placement opens the harvest after D092 resolves");

  const rejectedSave = await page.request.post(new URL("/api/save", BASE).href, {data: {}});
  assert.equal(rejectedSave.ok(), false,
    "saving is blocked while the harvest after the D092 decision is still pending");
  await ctx.reload();
  const reloaded = await page.evaluate(() => state);
  assert.equal(reloaded.decision, null);
  const grownHarvest = await finishManuallyFedHarvest(reloaded);
  assert.equal(grownHarvest.sawFeeding, true, "the harvest feeding phase is resolved manually");
  assert.equal(grownHarvest.sawBreeding, true, "the two sheep reach the breeding phase");
  const finished = grownHarvest.view;
  const finalPlayer = finished.public.players[0];
  const expectedBonus = beforeGrowth.bonus_points ?? 0;
  assert.equal(finalPlayer.family, beforeGrowth.family + 1,
    "D092 created a newborn on the Fishing placement");
  assert.equal(finalPlayer.bonus_points ?? 0, expectedBonus,
    "A035 refunds the 2 bonus points D092 charged when the newborn returns from Fishing");
  const finishedSave = (await api("/api/save", {})).save_text;
  await ctx.reload();
  const afterFinishingReload = await page.evaluate(() => state);
  assert.equal(afterFinishingReload.public.players[0].bonus_points ?? 0,
    expectedBonus, "page reload after harvest does not pay A035 twice");
  assert.equal(afterFinishingReload.public.players[0].family, beforeGrowth.family + 1);
  const restoredFinished = await loadSaveText(ctx, finishedSave);
  assert.equal(restoredFinished.public.players[0].bonus_points ?? 0,
    expectedBonus, "restoring the finished harvest does not pay A035 twice");
  assert.equal(restoredFinished.public.players[0].family, beforeGrowth.family + 1);

  // Decline branch: the same final Fishing placement can decline D092 and
  // still finishes the harvest without creating a newborn or scoring A035.
  loaded = await loadSaveText(ctx, fixture);
  const declinedTurn = await playFishingViaUi();
  assert.equal(declinedTurn.ok, true, declinedTurn.text);
  assert.ok(declinedTurn.view.decision, "the loaded fixture offers the same D092 decision");
  const beforeDecline = declinedTurn.view.public.players[0];
  await ctx.reload();
  const decline = page.locator("#a168D092Decline");
  await decline.waitFor({state: "visible"});
  const declinedResult = await ctx.uiPost("/api/decision", () => decline.click());
  assert.equal(declinedResult.ok, true, declinedResult.text);
  assert.equal(declinedResult.view.decision, null);
  assert.ok(declinedResult.view.harvest, "declining still continues to the harvest");
  const declinedHarvest = await finishManuallyFedHarvest(declinedResult.view);
  assert.equal(declinedHarvest.sawFeeding, true);
  assert.equal(declinedHarvest.sawBreeding, true);
  const afterDecline = declinedHarvest.view.public.players[0];
  assert.equal(afterDecline.family, beforeDecline.family,
    "declining creates no family member");
  assert.equal(afterDecline.newborns, beforeDecline.newborns);
  assert.equal(afterDecline.bonus_points ?? 0, beforeDecline.bonus_points ?? 0,
    "no newborn means A035 scores nothing");
  await page.waitForFunction(() => !busy);
  assert.deepEqual(errors, []);
});

async function idleUntil(api, view, done) {
  for (let step = 0; step < 160; step++) {
    if (view.harvest) { view = await finishHarvestApi(api, view); continue; }
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type} during setup`);
    if (done(view)) return view;
    if (view.public.finished) throw new Error("game finished before reaching the requested state");
    const action = idleAction(view);
    assert.ok(action, `no idle action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  throw new Error("setup did not reach the requested state within the step budget");
}
