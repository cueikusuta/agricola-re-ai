"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, saveReload} = require("./support/verify.cjs");

test("E164: Mountain Plowman gains 1 sheep when plowing a field", {
  timeout: 120000,
}, async t => {
  const ctx = await prepare(t, ["E164"], ["E164"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await advanceUntil(api, ctx.view, v => v.legal.includes("lessons") && !v.decision);
  await reload();
  const played = await playOccupation(api, page, ctx, "E164");
  assert.ok(played.public.players[0].played_cards.includes("E164"));

  view = await advanceUntil(api, played, v => v.legal.includes("farmland") && !v.decision);
  await reload();
  const before = view.public.players[0];
  assert.equal(before.pet, null);
  await ctx.openSpace("farmland");
  await page.locator("#cell").fill("1");
  const plowed = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(plowed.ok, true, plowed.text);
  const after = plowed.view.public.players[0];
  assert.equal(after.pet, "sheep", "the plowed field grants 1 sheep");
  assert.equal(after.pet, "sheep");
  await reload();
  assert.equal(await page.evaluate(() => state.public.players[0].pet), "sheep",
    "the sheep stays after a reload");
  const preSave = await (await page.request.get(new URL("/api/state", page.url()).href)).json();
  const restored = await saveReload(page);
  assert.deepEqual(restored.view.public.players[0].supply, preSave.public.players[0].supply, "save -> load restores the supply");
  assert.deepEqual(errors, []);
});
