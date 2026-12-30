"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, start} = require("./support/verify-batch2.cjs");

test("A123: Frame Builder offers the optional 1 wood substitution for renovation", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A123", {wood: 8, clay: 8, reed: 6, food: 14});
  const ctx = await start(t, {cardIds: ["A123", "E2E_SETUP_A123"], definitions: {E2E_SETUP_A123: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A123");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  view = await playOccupation(ctx, "A123");
  view = await drive(api, view, v => v.legal.includes("house_redevelopment") && !v.decision, v => idleAction(v));
  await ctx.reload();
  const quotes = await ctx.page.evaluate(() => state.detail_hints?.house_redevelopment?.renovation_payments);
  assert.ok(quotes?.some(quote => quote.wood),
    "a wooden renovation payment must be offered by the browser");
  const before = view.public.players[0];
  await ctx.openSpace("house_redevelopment");
  await ctx.page.locator("#renovationTender").selectOption("wood_fb");
  const played = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  view = played.view;
  const after = view.public.players[0];
  assert.equal(after.house, "clay", "the selected renovation completes");
  assert.equal(after.supply.wood, before.supply.wood - 1,
    "the wooden payment spends 1 wood");
  assert.equal(after.supply.clay, before.supply.clay,
    "the wooden payment replaces 2 clay with 1 wood");
  assert.equal(after.supply.reed, before.supply.reed - 1,
    "the wooden payment still pays the 1 reed");
});
