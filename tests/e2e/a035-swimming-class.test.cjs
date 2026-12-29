"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, finishHarvestApi, idleAction, playMinor, playOccupation, start} = require("./support/verify-batch2.cjs");

test("A035: Swimming Class scores 2 bonus points for a newborn returned from Fishing", {
  timeout: 180000,
  skip: "No standard card combination creates a newborn on the Fishing placement; fixture-only coverage cannot establish a browser pass for A035",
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
  // Test fixture: grants Family Growth on the Fishing placement so the
  // placement.newborn@1 attribution exists for A035 to score.
  const newbornOnFishing = {
    id: "E2E_NEWBORN_FISH", kind: "occupation", cost: [], points: 0,
    effects: [{AfterWorkerSpaceFamilyGrowth: {space: "fishing", food_amount: 1}}],
  };
  const ctx = await start(t, {
    cardIds: ["A035", "E2E_SETUP_A035", "E2E_NEWBORN_FISH"],
    definitions: {E2E_SETUP_A035: setup, E2E_NEWBORN_FISH: newbornOnFishing},
  });
  const {page, errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A035");
  view = await drive(api, view,
    v => v.legal.includes("farm_expansion") && !v.decision, v => idleAction(v));
  const cell = view.public.players[0].farm.findIndex(c => c.tile === "Empty");
  view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [cell], stables: []}}});
  assert.equal(view.public.players[0].farm.filter(c => c.tile === "Room").length, 3);
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "A035");
  assert.ok(view.public.players[0].played_cards.includes("A035"));
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  view = await playOccupation(ctx, "E2E_NEWBORN_FISH");
  view = await drive(api, view, v => v.legal.includes("fishing") && !v.decision, v => idleAction(v));
  await reload();
  const before = view.public.players[0];
  const beforeBonus = before.bonus_points ?? 0;
  await ctx.openSpace("fishing");
  const fished = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(fished.ok, true, fished.text);
  const afterFish = fished.view.public.players[0];
  assert.equal(afterFish.family, before.family + 1, "fixture growth created a newborn on the Fishing placement");
  assert.equal(afterFish.newborns, before.newborns + 1);
  assert.equal(afterFish.bonus_points ?? 0, beforeBonus, "bonus is paid at returning home");

  let current = fished.view;
  const round = current.public.round;
  let guard = 0;
  while (guard++ < 30 && current.public.round === round && !current.public.finished) {
    if (current.harvest) { current = await finishHarvestApi(api, current); continue; }
    const action = idleAction(current);
    if (!action) break;
    current = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(current.public.players[0].bonus_points, beforeBonus + 2,
    "2 bonus points per newborn returned from Fishing");
  assert.deepEqual(errors, []);
});
