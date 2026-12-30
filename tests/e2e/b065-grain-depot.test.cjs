"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, safe, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

// Known gap: B065 prints only alternative costs (2 wood / 2 clay / 2 stone).
// The Web minor-improvement form has no payment selector for B065, so the
// choice of paid material is never offered and the play is rejected.
test("B065: Grain Depot offers the 2 wood / 2 clay / 2 stone alternative cost in the browser", {
  timeout: 180000,
  todo: "B065 has no Web payment option in the minor-improvement form (explicitMinorPayments omits B065)",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B065", {wood: 4, clay: 4, stone: 4, food: 10});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B065", "E2E_SETUP_B065"],
    definitions: {E2E_SETUP_B065: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B065");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  await ctx.reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("B065");
  const payment = page.locator("#coopPayment");
  assert.equal(await payment.isVisible(), true,
    "the Web form must offer a payment choice for B065's alternative costs");
  const options = await payment.locator("option").evaluateAll(items => items.map(item => item.textContent));
  assert.ok(options.some(text => /木2/.test(text)), "2 wood option is offered");
  assert.ok(options.some(text => /レンガ2/.test(text)), "2 clay option is offered");
  assert.ok(options.some(text => /石2/.test(text)), "2 stone option is offered");
  await payment.selectOption({label: "木2"});
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.ok(played.view.public.players[0].played_cards.includes("B065"));
  void playMinor;
  assert.deepEqual(errors, []);
});
