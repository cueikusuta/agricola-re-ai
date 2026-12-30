"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, saveReload} = require("./support/verify.cjs");

test("E118: Kindling Gatherer gains 1 wood when taking food from an action space", {
  timeout: 120000,
}, async t => {
  const ctx = await prepare(t, ["E118"], ["E118"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await advanceUntil(api, ctx.view, v => v.legal.includes("lessons") && !v.decision);
  await reload();
  const played = await playOccupation(api, page, ctx, "E118");
  assert.ok(played.public.players[0].played_cards.includes("E118"));

  view = await advanceUntil(api, played, v => v.legal.includes("day_laborer") && !v.decision);
  await reload();
  const before = view.public.players[0];
  await ctx.openSpace("day_laborer");
  const worked = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(worked.ok, true, worked.text);
  const after = worked.view.public.players[0];
  assert.equal(after.supply.food, before.supply.food + 2, "Day Laborer gives 2 food");
  assert.equal(after.supply.wood, before.supply.wood + 1, "Kindling Gatherer adds 1 wood");
  const preSave = await (await page.request.get(new URL("/api/state", page.url()).href)).json();
  const restored = await saveReload(page);
  assert.deepEqual(restored.view.public.players[0].supply, preSave.public.players[0].supply, "save -> load restores the supply");
  assert.deepEqual(errors, []);
});
