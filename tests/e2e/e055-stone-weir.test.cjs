"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation} = require("./support/verify.cjs");

test("E055: Stone Weir adds 4/3/2/1 food after Fishing for 0/1/2/3 accumulated food", {
  timeout: 120000,
}, async t => {
  const setup1 = setupOccupation("E2E_SETUP1_E055", {stone: 1});
  const setup2 = setupOccupation("E2E_SETUP2_E055", {});
  const ctx = await prepare(t, ["E055", setup1, setup2], ["E055", "E2E_SETUP1_E055", "E2E_SETUP2_E055"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP1_E055");
  view = await advanceUntil(api, view, v => v.legal.includes("lessons") && !v.decision);
  await reload();
  view = await playOccupation(api, page, ctx, "E2E_SETUP2_E055");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const beforePlay = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E055");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.equal(played.view.public.players[0].supply.stone, beforePlay.supply.stone - 1, "1 stone cost");

  view = await advanceUntil(api, played.view, v => v.legal.includes("fishing") && !v.decision);
  await reload();
  const before = view.public.players[0];
  const accumulated = view.public.accumulations.fishing ?? 0;
  const bonusTable = {0: 4, 1: 3, 2: 2, 3: 1};
  const bonus = bonusTable[Math.min(accumulated, 3)] ?? 0;
  await ctx.openSpace("fishing");
  const fished = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(fished.ok, true, fished.text);
  assert.equal(fished.view.public.players[0].supply.food, before.supply.food + accumulated + bonus,
    `Fishing gives ${accumulated} food plus the E055 bonus ${bonus}`);
  assert.deepEqual(errors, []);
});
