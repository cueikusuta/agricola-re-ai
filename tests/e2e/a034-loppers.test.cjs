"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {BASE, drive, idleAction, playMinor, playOccupation, start} = require("./support/verify-batch2.cjs");

test("A034: Loppers offers the optional fence-exchange for 2 food and 1 point", {
  timeout: 180000,
}, async t => {
  const setup1 = {
    id: "E2E_SETUP_A034_1", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 20}},
      {OnPlayGain: {good: "clay", amount: 6}},
      {OnPlayGain: {good: "reed", amount: 4}},
      {OnPlayGain: {good: "stone", amount: 4}},
      {OnPlayGain: {good: "food", amount: 8}},
    ],
  };
  const setup2 = {id: "E2E_SETUP_A034_2", kind: "occupation", cost: [], points: 0, effects: []};
  const ctx = await start(t, {
    cardIds: ["A034", "E2E_SETUP_A034_1", "E2E_SETUP_A034_2"],
    definitions: {E2E_SETUP_A034_1: setup1, E2E_SETUP_A034_2: setup2},
  });
  const {page, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A034_1");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  view = await playOccupation(ctx, "E2E_SETUP_A034_2");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "A034");
  view = await drive(api, view,
    v => v.legal.includes("fencing") && !v.decision,
    v => v.legal.includes("forest") ? ["forest", "None"] : idleAction(v));
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[13]]}}});
  assert.ok(view.decision, "A034 must offer the optional 1 wood + 1 fence exchange decision");
  assert.equal(view.decision.type, "after_worker_optional");
  assert.equal(view.decision.source_card, "A034");
  const before = view.public.players[0];
  await reload();
  const missing = await page.request.post(new URL("/api/decision", BASE).href, {
    data: {decision_id: view.decision.decision_id},
  });
  assert.equal(missing.ok(), false, "a missing confirmed value is rejected");
  const accept = page.locator("#afterWorkerOptionalAccept");
  await accept.waitFor({state: "visible"});
  const resolved = await ctx.uiPost("/api/decision", () => accept.click());
  assert.equal(resolved.ok, true, resolved.text);
  assert.equal(resolved.view.decision, null);
  const after = resolved.view.public.players[0];
  assert.equal(after.supply.wood, before.supply.wood - 1, "1 wood is paid");
  assert.equal(after.supply.food, before.supply.food + 2, "2 food is gained");
  assert.equal(after.bonus_points ?? 0, (before.bonus_points ?? 0) + 1, "1 bonus point is gained");
  assert.equal(after.fences_paid ?? 0, (before.fences_paid ?? 0) + 1, "1 stock fence is paid");
});
