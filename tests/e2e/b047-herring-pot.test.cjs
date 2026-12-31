"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation} = require("./support/verify.cjs");

test("B047: Herring Pot puts 1 food on the next 3 rounds after Fishing", {
  timeout: 120000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B047", {clay: 1});
  const ctx = await prepare(t, ["B047", setup], ["B047", "E2E_SETUP_B047"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_B047");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const beforePlay = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("B047");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.equal(played.view.public.players[0].supply.clay, beforePlay.supply.clay - 1, "1 clay cost");
  assert.ok(played.view.public.players[0].played_cards.includes("B047"));

  view = await advanceUntil(api, played.view, v => v.legal.includes("fishing") && !v.decision);
  await reload();
  const round = view.public.round;
  await ctx.openSpace("fishing");
  const fished = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(fished.ok, true, fished.text);
  const schedule = fished.view.public.well_food_schedule ?? {};
  const deliveries = fished.view.public.players[0].round_space_deliveries ?? {};
  for (const offset of [1, 2, 3]) {
    assert.ok((schedule[round + offset] ?? []).includes(0),
      `round +${offset} should receive the B047 food (schedule=${JSON.stringify(schedule)}, deliveries=${JSON.stringify(deliveries)})`);
  }
  assert.deepEqual(errors, []);
});
