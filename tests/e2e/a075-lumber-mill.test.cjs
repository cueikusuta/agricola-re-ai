"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation} = require("./support/verify.cjs");

test("A075: Lumber Mill discounts every improvement by 1 wood", {
  timeout: 120000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A075", {stone: 2, wood: 2});
  const discounted = {
    id: "E2E_WOOD_IMPROVEMENT", kind: "minor_improvement", cost: [["wood", 2]], points: 0, effects: [],
  };
  const ctx = await prepare(t, ["A075", setup, discounted],
    ["A075", "E2E_SETUP_A075", "E2E_WOOD_IMPROVEMENT"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_A075");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const beforePlay = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("A075");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.equal(played.view.public.players[0].supply.stone, beforePlay.supply.stone - 2, "2 stone cost");
  assert.ok(played.view.public.players[0].played_cards.includes("A075"));

  view = await advanceUntil(api, played.view,
    v => v.legal.includes("meeting_place") && !v.decision, 200);
  await reload();
  const beforeSecond = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E2E_WOOD_IMPROVEMENT");
  const secondPlayed = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(secondPlayed.ok, true, secondPlayed.text);
  assert.equal(secondPlayed.view.public.players[0].supply.wood, beforeSecond.supply.wood - 1,
    "the 2-wood improvement is discounted to 1 wood");
  assert.deepEqual(errors, []);
});
