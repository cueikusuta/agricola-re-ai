"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {
  drive, idleAction, playMinor, playOccupation, saveReload, start,
} = require("./support/verify-b-batch.cjs");

test("B015: Carpenter's Bench offers a pasture paid only from the forest wood and one free fence segment", {
  timeout: 150000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B015", {wood: 2});
  const ctx = await start(t, {cardIds: ["B015", "E2E_SETUP_B015"], definitions: {E2E_SETUP_B015: setup}});
  const {page, errors, api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B015");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "B015");
  assert.equal(view.public.players[0].supply.wood, 1, "1 wood printed cost leaves 1 wood");

  await ctx.reload();
  await ctx.openSpace("forest");
  const cut = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(cut.ok, true, cut.text);
  assert.equal(cut.view.decision?.type, "b015_pasture", "the optional pasture is offered");
  assert.equal(cut.view.decision?.source_card, "B015");
  const before = cut.view.public.players[0];
  assert.equal(before.pastures.length, 0, "no pasture before accepting");
  assert.equal(before.supply.wood, 4, "the forest pile adds 3 wood");

  const proposal = cut.view.decision.hints.proposals[0];
  assert.ok(proposal, "at least one pasture within the gained wood is proposed");
  await ctx.reload();
  await page.locator("#b015PastureDecision").click();
  await page.locator("#pastures").fill(proposal.pastures[0].join(","));
  const accepted = await ctx.uiPost("/api/decision", () => page.locator("#confirm").click());
  assert.equal(accepted.ok, true, accepted.text);
  const after = accepted.view.public.players[0];
  assert.equal(after.pastures.length, 1, "one pasture is built");
  assert.deepEqual(after.pastures[0].cells, proposal.pastures[0]);
  assert.equal(after.supply.wood, before.supply.wood - proposal.cost_wood,
    "only the gained wood budget is spent");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].pastures.length, 1);
    assert.equal(loaded.public.players[0].supply.wood, after.supply.wood);
  });
  assert.deepEqual(errors, []);
});
