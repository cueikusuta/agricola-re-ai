"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation} = require("./support/verify.cjs");

// Current Web UI gap: A004 is absent from the minor-improvement payment table in
// web/index.html, so the client sends PlayMinor without a cost option and the
// server rejects it with 400 ("card requires a choice"). Enable this test once
// the payment selector is wired.
test("A004: pay the selected alternative cost and gain wood per room", {
  timeout: 120000,
  skip: "Web UI lacks the A004 alternative-cost selector; reproduction in the PR body",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A004", {food: 5, grain: 2});
  const ctx = await prepare(t, ["A004", setup], ["A004", "E2E_SETUP_A004"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_A004");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const before = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("A004");
  const payment = page.locator("#coopPayment");
  await payment.waitFor({state: "visible"});
  await payment.selectOption("0");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.deepEqual(played.payload.detail, {PlayMinorChoice: {card_id: "A004", option: 0}});
  const after = played.view.public.players[0];
  const rooms = after.farm.filter(cell => cell.tile === "Room" || (cell.tile && cell.tile.Room)).length;
  const extra = rooms > after.family ? 1 : 0;
  assert.equal(after.supply.food, before.supply.food - 2);
  assert.equal(after.supply.grain, before.supply.grain);
  assert.equal(after.supply.wood, before.supply.wood + rooms + extra);
  assert.equal(after.played_cards.includes("A004"), false);
  assert.deepEqual(errors, []);
});
