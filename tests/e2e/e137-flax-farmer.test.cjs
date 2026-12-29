"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, saveReload} = require("./support/verify.cjs");

test("E137: Flax Farmer gains 1 grain when using the Reed Bank", {
  timeout: 120000,
}, async t => {
  const ctx = await prepare(t, ["E137"], ["E137"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await advanceUntil(api, ctx.view, v => v.legal.includes("lessons") && !v.decision);
  await reload();
  const played = await playOccupation(api, page, ctx, "E137");
  assert.ok(played.public.players[0].played_cards.includes("E137"));

  view = await advanceUntil(api, played, v => v.legal.includes("reed_bank") && !v.decision);
  await reload();
  const before = view.public.players[0];
  await ctx.openSpace("reed_bank");
  const worked = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(worked.ok, true, worked.text);
  const after = worked.view.public.players[0];
  assert.equal(after.supply.grain, before.supply.grain + 1, "Flax Farmer adds 1 grain");
  assert.ok(after.supply.reed > before.supply.reed, "Reed Bank still gives reed");
  const preSave = await (await page.request.get(new URL("/api/state", page.url()).href)).json();
  const restored = await saveReload(page);
  assert.deepEqual(restored.view.public.players[0].supply, preSave.public.players[0].supply, "save -> load restores the supply");
  assert.deepEqual(errors, []);
});
