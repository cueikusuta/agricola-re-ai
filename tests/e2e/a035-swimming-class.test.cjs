"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {finishHarvestApi, idleAction, playMinor, playOccupation, start} = require("./support/verify-batch2.cjs");

const IDLE_WITHOUT_FISHING = [
  "day_laborer", "grain_seeds", "clay_pit", "reed_bank", "resource_market",
  "western_quarry", "eastern_quarry", "traveling_players", "hollow",
  "copse", "grove", "forest",
];

test("A035: Swimming Class scores 2 bonus points for a newborn returned from Fishing", {
  timeout: 180000,
}, async t => {
  const setup = {
    id: "E2E_SETUP_A035", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 10}},
      {OnPlayGain: {good: "clay", amount: 6}},
      {OnPlayGain: {good: "reed", amount: 6}},
      {OnPlayGain: {good: "stone", amount: 6}},
      {OnPlayGain: {good: "food", amount: 12}},
    ],
  };
  // D092 Child Ombudsman is a standard occupation: from round 5 onward, after
  // any own worker action, the owner may grow their family for -2 bonus
  // points when an empty room is available. Using it on Fishing creates the
  // real placement.newborn@1 attribution A035 scores.
  const ctx = await start(t, {
    cardIds: ["A035", "D092", "E2E_SETUP_A035"],
    definitions: {E2E_SETUP_A035: setup},
  });
  const {page, errors, api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A035");
  view = await idleUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  view = await playMinor(ctx, "A035");
  assert.ok(view.public.players[0].played_cards.includes("A035"));

  view = await idleUntil(api, view, v => {
    const rooms = v.detail_hints?.farm_expansion?.room_cells ?? [];
    return v.legal.includes("farm_expansion") && rooms.length > 0 && !v.decision;
  });
  const roomCell = view.detail_hints.farm_expansion.room_cells[0];
  view = await api("/api/play", {
    space: "farm_expansion",
    detail: {Build: {rooms: [roomCell], stables: []}},
  });
  assert.equal(view.public.players[0].farm.filter(c => c.tile === "Room").length, 3);

  // Wait for round 5+ so D092 can offer growth; play it at Lessons.
  view = await idleUntil(api, view, v =>
    v.public.round >= 5 && v.legal.includes("lessons") && !v.decision);
  view = await playOccupation(ctx, "D092", "lessons");
  assert.ok(view.public.players[0].played_cards.includes("D092"));

  // Move to a human Fishing placement, declining any D092 offer raised by
  // other worker actions along the way.
  let fishingTurn = null;
  for (let step = 0; step < 200 && !fishingTurn; step++) {
    if (view.harvest) { view = await finishHarvestApi(api, view); continue; }
    if (view.decision) {
      assert.equal(view.decision.type, "a168_d092_growth");
      view = await api("/api/decision", {decision_id: view.decision.decision_id, confirmed: false});
      continue;
    }
    if (view.public.finished) break;
    if (view.public.round >= 5 && view.legal.includes("fishing")) {
      view = await api("/api/play", {space: "fishing", detail: "None"});
      fishingTurn = view;
      break;
    }
    const space = IDLE_WITHOUT_FISHING.find(id => view.legal.includes(id));
    assert.ok(space, `no idle action at round ${view.public.round}`);
    view = await api("/api/play", {space, detail: "None"});
  }
  assert.ok(fishingTurn, "reach a human Fishing placement after round 5");
  assert.ok(fishingTurn.decision, "D092 offers the optional growth on Fishing");
  assert.equal(fishingTurn.decision.type, "a168_d092_growth");
  const beforeGrowth = fishingTurn.public.players[0];
  await ctx.reload();
  const accept = page.locator("#a168D092Accept");
  await accept.waitFor({state: "visible"});
  const grownResult = await ctx.uiPost("/api/decision", () => accept.click());
  assert.equal(grownResult.ok, true, grownResult.text);
  const grown = grownResult.view;
  const afterGrowth = grown.public.players[0];
  assert.equal(afterGrowth.family, beforeGrowth.family + 1, "D092 created a newborn on the Fishing placement");
  assert.equal(afterGrowth.newborns, beforeGrowth.newborns + 1);
  const bonusBeforeReturn = afterGrowth.bonus_points ?? 0;

  let current = grown;
  const round = current.public.round;
  let guard = 0;
  while (guard++ < 80 && current.public.round === round && !current.public.finished) {
    if (current.harvest) { current = await finishHarvestApi(api, current); continue; }
    if (current.decision) {
      assert.equal(current.decision.type, "a168_d092_growth");
      current = await api("/api/decision", {decision_id: current.decision.decision_id, confirmed: false});
      continue;
    }
    const action = idleAction(current, ["fishing"]);
    if (!action) break;
    current = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(current.public.players[0].bonus_points ?? 0, bonusBeforeReturn + 2,
    "2 bonus points per newborn returned from Fishing");
  await page.waitForFunction(() => !busy);
  assert.deepEqual(errors, []);
});

async function idleUntil(api, view, done) {
  for (let step = 0; step < 120; step++) {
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
