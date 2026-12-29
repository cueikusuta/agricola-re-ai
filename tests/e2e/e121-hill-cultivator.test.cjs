"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, saveReload} = require("./support/verify.cjs");

test("E121: Hill Cultivator gains 2 clay after using Grain Seeds", {
  timeout: 120000,
}, async t => {
  const ctx = await prepare(t, ["E121"], ["E121"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await advanceUntil(api, ctx.view, v => v.legal.includes("lessons") && !v.decision);
  await reload();
  const played = await playOccupation(api, page, ctx, "E121");
  assert.ok(played.public.players[0].played_cards.includes("E121"));

  view = await advanceUntil(api, played, v => v.legal.includes("grain_seeds") && !v.decision);
  await reload();
  const before = view.public.players[0];
  await ctx.openSpace("grain_seeds");
  const worked = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(worked.ok, true, worked.text);
  const after = worked.view.public.players[0];
  assert.equal(after.supply.grain, before.supply.grain + 1, "Grain Seeds gives 1 grain");
  assert.equal(after.supply.clay, before.supply.clay + 2, "Hill Cultivator adds 2 clay");
  const preSave = await (await page.request.get(new URL("/api/state", page.url()).href)).json();
  const restored = await saveReload(page);
  assert.deepEqual(restored.view.public.players[0].supply, preSave.public.players[0].supply, "save -> load restores the supply");
  assert.deepEqual(errors, []);
});
