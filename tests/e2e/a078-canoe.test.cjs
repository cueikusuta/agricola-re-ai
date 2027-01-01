"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation} = require("./support/verify.cjs");

test("A078: Canoe adds 1 food and 1 reed to the Fishing space", {
  timeout: 120000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A078", {wood: 3});
  const ctx = await prepare(t, ["A078", setup], ["A078", "E2E_SETUP_A078"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_A078");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const beforePlay = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("A078");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.equal(played.view.public.players[0].supply.wood, beforePlay.supply.wood - 2, "2 wood cost");
  assert.ok(played.view.public.players[0].played_cards.includes("A078"));

  view = await advanceUntil(api, played.view, v => v.legal.includes("fishing") && !v.decision);
  await reload();
  const before = view.public.players[0];
  await ctx.openSpace("fishing");
  const fished = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(fished.ok, true, fished.text);
  const after = fished.view.public.players[0];
  assert.equal(after.supply.food, before.supply.food + 3, "Fishing 2 food plus Canoe 1 food");
  assert.equal(after.supply.reed, before.supply.reed + 1, "Canoe adds 1 reed");
  assert.deepEqual(errors, []);
});
