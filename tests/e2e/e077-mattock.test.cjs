"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation, saveReload} = require("./support/verify.cjs");

test("E077: Mattock gains 1 clay when taking reed or stone from an action space", {
  timeout: 120000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_E077", {wood: 1});
  const ctx = await prepare(t, ["E077", setup], ["E077", "E2E_SETUP_E077"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_E077");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const beforePlay = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E077");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.equal(played.view.public.players[0].supply.wood, beforePlay.supply.wood - 1, "1 wood cost");

  view = await advanceUntil(api, played.view, v => v.legal.includes("reed_bank") && !v.decision);
  await reload();
  const before = view.public.players[0];
  await ctx.openSpace("reed_bank");
  const worked = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(worked.ok, true, worked.text);
  const after = worked.view.public.players[0];
  assert.equal(after.supply.clay, before.supply.clay + 1, "extra 1 clay from Mattock");
  assert.ok(after.supply.reed > before.supply.reed, "Reed Bank still gives reed");
  const preSave = await (await page.request.get(new URL("/api/state", page.url()).href)).json();
  const restored = await saveReload(page);
  assert.deepEqual(restored.view.public.players[0].supply, preSave.public.players[0].supply, "save -> load restores the supply");
  assert.deepEqual(errors, []);
});
