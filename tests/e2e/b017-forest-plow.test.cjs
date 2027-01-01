"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {
  drive, fieldCount, idleAction, playMinor, playOccupation, saveReload, start,
} = require("./support/verify-b-batch.cjs");

test("B017: Forest Plow offers 2 wood for 1 field after a wood accumulation space and returns the wood there", {
  timeout: 150000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B017", {wood: 3});
  const ctx = await start(t, {cardIds: ["B017", "E2E_SETUP_B017"], definitions: {E2E_SETUP_B017: setup}});
  const {page, errors, api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B017");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "B017");
  assert.equal(view.public.players[0].supply.wood, 2, "1 wood printed cost leaves 2 wood");

  await ctx.reload();
  await ctx.openSpace("forest");
  const cut = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(cut.ok, true, cut.text);
  assert.equal(cut.view.decision?.type, "after_worker_optional", "the optional plow is offered");
  assert.equal(cut.view.decision?.source_card, "B017");
  assert.equal(cut.view.decision?.action, "spend_plow_field");
  const before = cut.view.public.players[0];
  assert.equal(fieldCount(before), 0, "no field before accepting");
  assert.equal(before.supply.wood, 5, "the forest pile adds 3 wood");

  await ctx.reload();
  const accepted = await ctx.uiPost("/api/decision", () => page.locator("#afterWorkerOptionalAccept").click());
  assert.equal(accepted.ok, true, accepted.text);
  const after = accepted.view.public.players[0];
  assert.equal(fieldCount(after), 1, "one field is plowed");
  assert.equal(after.supply.wood, before.supply.wood - 2, "2 wood paid");
  assert.equal(accepted.view.public.accumulations.forest, 2, "the paid wood returns to the forest pile");
  await saveReload(ctx, loaded => {
    assert.equal(fieldCount(loaded.public.players[0]), 1);
    assert.equal(loaded.public.accumulations.forest, 2);
  });
  assert.deepEqual(errors, []);
});
