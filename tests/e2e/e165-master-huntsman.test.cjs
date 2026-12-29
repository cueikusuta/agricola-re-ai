"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation, saveReload} = require("./support/verify.cjs");

test("E165: Master Huntsman gains 1 boar on play and 1 boar for each major improvement built", {
  timeout: 120000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_E165", {clay: 2});
  const ctx = await prepare(t, ["E165", setup], ["E165", "E2E_SETUP_E165"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_E165");
  view = await advanceUntil(api, view, v => v.legal.includes("lessons") && !v.decision);
  await reload();
  const before = view.public.players[0];
  const played = await playOccupation(api, page, ctx, "E165");
  const after = played.public.players[0];
  assert.ok(after.played_cards.includes("E165"));
  assert.equal(after.pet, "boar", "the on-play boar is kept as the house pet");
  assert.equal(before.pet, null);

  view = await advanceUntil(api, played, v => v.legal.includes("major_improvement") && !v.decision);
  await reload();
  const beforeBuild = view.public.players[0];
  await ctx.openSpace("major_improvement");
  await page.locator("#buy").selectOption("fireplace2");
  const built = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(built.ok, true, built.text);
  const afterBuild = built.view.public.players[0];
  assert.ok(afterBuild.improvements.includes("fireplace2"), "Fireplace is built");
  assert.equal(afterBuild.supply.clay, beforeBuild.supply.clay - 2, "Fireplace costs 2 clay");
  assert.equal(afterBuild.supply.food, beforeBuild.supply.food + 2,
    "the major-improvement boar has no pen and is cooked for 2 food");
  const preSave = await (await page.request.get(new URL("/api/state", page.url()).href)).json();
  const restored = await saveReload(page);
  assert.deepEqual(restored.view.public.players[0].supply, preSave.public.players[0].supply, "save -> load restores the supply");
  assert.deepEqual(errors, []);
});
