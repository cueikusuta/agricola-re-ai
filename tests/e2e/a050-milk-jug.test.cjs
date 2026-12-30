"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A050: Milk Jug gives the owner 3 food and each other player 1 food on any Cattle Market use", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A050", {clay: 1, food: 12});
  const ctx = await start(t, {cardIds: ["A050", "E2E_SETUP_A050"], definitions: {E2E_SETUP_A050: setup}});
  const {page, errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A050");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  view = await playMinor(ctx, "A050");
  assert.ok(view.public.players[0].played_cards.includes("A050"));
  assert.equal(view.public.players[0].supply.clay, 0, "A050 costs 1 clay");

  view = await drive(api, view,
    v => v.legal.includes("cattle_market") && !v.decision && (v.public.animal_accumulations?.cattle_market ?? 0) > 0,
    v => v.legal.includes("forest") ? ["forest", "None"] : idleAction(v));
  await reload();
  const accumulated = view.public.animal_accumulations.cattle_market;
  const before = view.public.players.map(p => p.supply.food);
  await ctx.openSpace("cattle_market");
  if (accumulated >= 1) await page.locator("#pet").check();
  if (accumulated > 1) await page.locator("#discard").fill(String(accumulated - 1));
  const used = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(used.ok, true, used.text);
  const after = used.view.public.players.map(p => p.supply.food);
  assert.equal(after[0], before[0] + 3, "the owner gains 3 food");
  assert.equal(after[1], before[1] + 1, "the other player gains 1 food");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.food, after[0]);
    assert.equal(loaded.public.players[1].supply.food, after[1]);
    assert.ok(loaded.public.players[0].played_cards.includes("A050"));
  });
  assert.deepEqual(errors, []);
});
