"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, saveReload} = require("./support/verify.cjs");

test("E065: Almsbag gains floor(completed rounds / 2) grain with no occupation in play", {
  timeout: 120000,
}, async t => {
  const ctx = await prepare(t, ["E065"], ["E065"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  const view = await advanceUntil(api, ctx.view,
    v => v.public.round >= 3 && v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const before = view.public.players[0];
  const expected = Math.floor((view.public.round - 1) / 2);
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E065");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(after.supply.grain, before.supply.grain + expected,
    `round ${view.public.round} gives ${expected} grain`);
  assert.ok(after.played_cards.includes("E065"));
  const preSave = await (await page.request.get(new URL("/api/state", page.url()).href)).json();
  const restored = await saveReload(page);
  assert.deepEqual(restored.view.public.players[0].supply, preSave.public.players[0].supply, "save -> load restores the supply");
  assert.deepEqual(errors, []);
});
