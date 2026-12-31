"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation} = require("./support/verify.cjs");

test("C045: Stew puts 1 food on the next 4 rounds after using Day Laborer", {
  timeout: 150000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C045", {clay: 1});
  const ctx = await prepare(t, ["C045", setup], ["C045", "E2E_SETUP_C045"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_C045");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const beforePlay = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("C045");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.equal(played.view.public.players[0].supply.clay, beforePlay.supply.clay - 1, "1 clay cost");
  assert.ok(played.view.public.players[0].played_cards.includes("C045"));

  view = await advanceUntil(api, played.view, v => v.legal.includes("day_laborer") && !v.decision);
  await reload();
  const round = view.public.round;
  await ctx.openSpace("day_laborer");
  const worked = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(worked.ok, true, worked.text);
  const deliveries = worked.view.public.players[0].round_space_deliveries ?? {};
  for (const offset of [1, 2, 3, 4]) {
    const entries = deliveries[round + offset] ?? [];
    const mine = entries.filter(entry => entry.card_id === "C045");
    assert.equal(mine.length, 1, `round +${offset} should receive the C045 food`);
    assert.deepEqual(mine[0].payload, {good: {good: "food", amount: 1}});
  }
  assert.deepEqual(errors, []);
});
