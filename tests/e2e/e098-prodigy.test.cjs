"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, saveReload} = require("./support/verify.cjs");

test("E098: Prodigy gains 1 bonus point per owned improvement as the first occupation", {
  timeout: 120000,
}, async t => {
  const ctx = await prepare(t, ["E098", "E060"], ["E098", "E060"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await advanceUntil(api, ctx.view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E060");
  const playedMinor = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(playedMinor.ok, true, playedMinor.text);
  assert.ok(playedMinor.view.public.players[0].played_cards.includes("E060"));

  view = await advanceUntil(api, playedMinor.view, v => v.legal.includes("lessons") && !v.decision);
  await reload();
  const before = view.public.players[0];
  const played = await playOccupation(api, page, ctx, "E098");
  const after = played.public.players[0];
  assert.ok(after.played_cards.includes("E098"));
  assert.equal(after.bonus_points ?? 0, (before.bonus_points ?? 0) + 1, "1 bonus point for the 1 owned improvement");
  const preSave = await (await page.request.get(new URL("/api/state", page.url()).href)).json();
  const restored = await saveReload(page);
  assert.deepEqual(restored.view.public.players[0].supply, preSave.public.players[0].supply, "save -> load restores the supply");
  assert.deepEqual(errors, []);
});
