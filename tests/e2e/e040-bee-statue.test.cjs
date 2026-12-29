"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation, saveReload} = require("./support/verify.cjs");

test("E040: Bee Statue stacks goods and gives the top one on Day Laborer", {
  timeout: 120000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_E040", {clay: 2});
  const ctx = await prepare(t, ["E040", setup], ["E040", "E2E_SETUP_E040"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_E040");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const beforePlay = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E040");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.equal(played.view.public.players[0].supply.clay, beforePlay.supply.clay - 2, "2 clay cost");
  assert.ok(played.view.public.players[0].played_cards.includes("E040"));

  view = await advanceUntil(api, played.view, v => v.legal.includes("day_laborer") && !v.decision);
  await reload();
  const before = view.public.players[0];
  await ctx.openSpace("day_laborer");
  const worked = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(worked.ok, true, worked.text);
  const after = worked.view.public.players[0];
  assert.equal(after.supply.food, before.supply.food + 2, "Day Laborer gives 2 food");
  assert.equal(after.supply.grain, before.supply.grain + 1, "top stacked good is 1 grain");
  const preSave = await (await page.request.get(new URL("/api/state", page.url()).href)).json();
  const restored = await saveReload(page);
  assert.deepEqual(restored.view.public.players[0].supply, preSave.public.players[0].supply, "save -> load restores the supply");
  assert.deepEqual(errors, []);
});
