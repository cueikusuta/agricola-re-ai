"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation} = require("./support/verify.cjs");

test("A067: Corn Scoop adds 1 grain to the Grain Seeds space", {
  timeout: 120000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A067", {wood: 2});
  const ctx = await prepare(t, ["A067", setup], ["A067", "E2E_SETUP_A067"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_A067");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("A067");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.equal(played.view.public.players[0].supply.wood,
    view.public.players[0].supply.wood - 1, "1 wood cost");
  assert.ok(played.view.public.players[0].played_cards.includes("A067"));

  view = await advanceUntil(api, played.view, v => v.legal.includes("grain_seeds") && !v.decision);
  await reload();
  const before = view.public.players[0];
  await ctx.openSpace("grain_seeds");
  const sown = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(sown.ok, true, sown.text);
  assert.equal(sown.view.public.players[0].supply.grain, before.supply.grain + 2,
    "Grain Seeds' 1 grain plus A067's extra 1 grain");
  assert.deepEqual(errors, []);
});
