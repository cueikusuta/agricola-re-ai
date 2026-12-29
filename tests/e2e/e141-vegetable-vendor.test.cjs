"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation, saveReload} = require("./support/verify.cjs");

test("E141: Vegetable Vendor gains 1 vegetable when using Major Improvement", {
  timeout: 120000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_E141", {clay: 3, stone: 4});
  const ctx = await prepare(t, ["E141", setup], ["E141", "E2E_SETUP_E141"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_E141");
  view = await advanceUntil(api, view, v => v.legal.includes("lessons") && !v.decision);
  await reload();
  const played = await playOccupation(api, page, ctx, "E141");
  assert.ok(played.public.players[0].played_cards.includes("E141"));

  view = await advanceUntil(api, played, v => v.legal.includes("major_improvement") && !v.decision);
  await reload();
  const before = view.public.players[0];
  await ctx.openSpace("major_improvement");
  await page.locator("#buy").selectOption("clay_oven");
  const built = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(built.ok, true, built.text);
  const after = built.view.public.players[0];
  assert.ok(after.improvements.includes("clay_oven"), "Clay Oven is built");
  assert.equal(after.supply.vegetable, before.supply.vegetable + 1, "Vegetable Vendor adds 1 vegetable");
  const preSave = await (await page.request.get(new URL("/api/state", page.url()).href)).json();
  const restored = await saveReload(page);
  assert.deepEqual(restored.view.public.players[0].supply, preSave.public.players[0].supply, "save -> load restores the supply");
  assert.deepEqual(errors, []);
});
