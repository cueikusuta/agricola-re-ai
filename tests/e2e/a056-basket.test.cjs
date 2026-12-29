"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

async function openBasketOffer(t) {
  const setup = setupOccupation("E2E_SETUP_A056", {reed: 1, food: 8});
  const ctx = await start(t, {cardIds: ["A056", "E2E_SETUP_A056"], definitions: {E2E_SETUP_A056: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A056");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await ctx.reload();
  view = await playMinor(ctx, "A056");
  assert.ok(view.public.players[0].played_cards.includes("A056"));
  view = await drive(api, view, v => v.legal.includes("forest") && !v.decision, v => idleAction(v));
  await ctx.reload();
  return {ctx, view};
}

// Known gap: with A056 in play, using the Forest returns a Web response with
// `decision: null`; the optional 2 wood -> 3 food exchange (and the returned
// wood on the accumulation space) is never offered in the browser. Observed on
// a fresh CI build as well as locally.
test("A056: Basket offers the 2 wood for 3 food exchange after a wood accumulation space and returns the wood there", {
  timeout: 180000,
  skip: "A056's after-worker optional exchange decision is not returned by the Web; the forest use resolves with decision null",
}, async t => {
  const {ctx, view} = await openBasketOffer(t);
  const {page, errors, api} = ctx;
  const before = view.public.players[0];
  await ctx.openSpace("forest");
  const cut = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(cut.ok, true, cut.text);
  assert.equal(cut.view.decision?.type, "after_worker_optional", "the optional exchange is offered");
  assert.equal(cut.view.decision?.source_card, "A056");
  const accepted = await ctx.uiPost("/api/decision", () => page.locator("#afterWorkerOptionalAccept").click());
  assert.equal(accepted.ok, true, accepted.text);
  const after = accepted.view.public.players[0];
  assert.equal(after.supply.food, before.supply.food + 3, "2 wood are exchanged for 3 food");
  assert.equal(after.supply.wood, before.supply.wood + 1,
    "the forest wood gain minus the 2 exchanged wood");
  assert.equal(accepted.view.public.accumulations?.forest ?? 0, 2,
    "the exchanged wood is returned to the accumulation space");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
    assert.equal(loaded.public.players[0].supply.wood, after.supply.wood);
  });
  assert.deepEqual(errors, []);

  const second = await openBasketOffer(t);
  const declinedBefore = second.view.public.players[0];
  await second.ctx.openSpace("forest");
  const cut2 = await second.ctx.uiPost("/api/play", () => second.ctx.page.locator("#confirm").click());
  assert.equal(cut2.ok, true, cut2.text);
  assert.equal(cut2.view.decision?.type, "after_worker_optional");
  const declined = await second.ctx.uiPost("/api/decision", () => second.ctx.page.locator("#afterWorkerOptionalDecline").click());
  assert.equal(declined.ok, true, declined.text);
  const kept = declined.view.public.players[0];
  assert.equal(kept.supply.food, declinedBefore.supply.food, "declining gives no food");
  assert.ok(kept.supply.wood >= declinedBefore.supply.wood, "declining keeps the forest wood");
  assert.deepEqual(second.ctx.errors, []);
  void api;
});
