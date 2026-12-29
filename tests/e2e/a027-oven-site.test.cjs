"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {BASE, drive, idleAction, playMinor, playOccupation, start} = require("./support/verify-batch2.cjs");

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
      {OnPlayGain: {good: "food", amount: 6}},
    ],
  };
  const ctx = await start(t, {cardIds: ["A027", "E2E_SETUP_A027"], definitions: {E2E_SETUP_A027: setup}});
  const {page, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A027");
  view = await drive(api, view,
    v => v.legal.includes("major_improvement") && !v.decision, v => idleAction(v));
  view = await api("/api/play",
    {space: "major_improvement", detail: {Buy: {improvement: "fireplace2", instant_bake: 0}}});
  view = await drive(api, view,
    v => v.legal.includes("major_improvement") && !v.decision, v => idleAction(v));
  view = await api("/api/play", {
    space: "major_improvement",
    detail: {BuyWithMode: {improvement: "hearth4", instant_baking: [], mode: "Pay"}},
  });
  assert.deepEqual(view.public.players[0].improvements, ["fireplace2", "hearth4"]);
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "A027");
  assert.ok(view.decision, "A027 must offer the optional oven build decision");
  assert.equal(view.decision.type, "a027_oven_build");
  assert.ok(view.decision.options.some(o => o.improvement_id === "clay_oven"));
  assert.ok(view.decision.options.some(o => o.improvement_id === "stone_oven"));
  const before = view.public.players[0];
  await reload();
  const missing = await page.request.post(new URL("/api/decision", BASE).href, {
    data: {decision_id: view.decision.decision_id},
  });
  assert.equal(missing.ok(), false, "a missing improvement value is rejected");
  const unoffered = await page.request.post(new URL("/api/decision", BASE).href, {
    data: {decision_id: view.decision.decision_id, improvement: "well"},
  });
  assert.equal(unoffered.ok(), false, "an unoffered oven is rejected");
  const button = page.locator("#actions button", {hasText: "レンガ暖炉"});
  await button.waitFor({state: "visible"});
  const resolved = await ctx.uiPost("/api/decision", () => button.click());
  assert.equal(resolved.ok, true, resolved.text);
  assert.equal(resolved.view.decision, null);
  const after = resolved.view.public.players[0];
  assert.ok(after.improvements.includes("clay_oven"), "the chosen Clay Oven is built");
  assert.equal(after.supply.clay, before.supply.clay - 1);
  assert.equal(after.supply.stone, before.supply.stone - 1);
  assert.equal(after.supply.wood, before.supply.wood, "2 wood was already gained when A027 was played");
});
