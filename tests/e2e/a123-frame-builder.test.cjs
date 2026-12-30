"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, start} = require("./support/verify-batch2.cjs");

// Known gap: A123's optional "1 wood instead of 2 clay/2 stone" substitution
// (once per room or per renovation action) is not offered in the browser.
// With A123 in play and enough clay, wood and reed, the renovation tender
// shows only the ordinary payment and `renovation_payments[0].wood` is null
// (engine quote returns no wood variant), and farm expansion offers no
// payment tender. The browser cannot choose the substitution. Enable once
// the wood option is quoted and rendered.
test("A123: Frame Builder offers the optional 1 wood substitution for renovation or room building", {
  timeout: 180000,
  skip: "A123's wood substitution is never offered by the browser tender (only ordinary renovation payment is listed); reproduction in the PR body",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A123", {wood: 8, clay: 8, reed: 6, food: 14});
  const ctx = await start(t, {cardIds: ["A123", "E2E_SETUP_A123"], definitions: {E2E_SETUP_A123: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A123");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  view = await playOccupation(ctx, "A123");
  view = await drive(api, view, v => v.legal.includes("house_redevelopment") && !v.decision, v => idleAction(v));
  const quotes = await ctx.page.evaluate(() => state.detail_hints?.house_redevelopment?.renovation_payments);
  assert.ok(quotes?.some(quote => quote.wood),
    "a wooden renovation payment must be offered by the browser");
});
