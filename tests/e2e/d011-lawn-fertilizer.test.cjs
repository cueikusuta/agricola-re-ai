"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, saveReload, start,
} = require("./support/verify-batch17.cjs");
const {richSetup} = require("./support/verify-batch19.cjs");

test("D011: Lawn Fertilizer lets a one-space pasture hold 3 animals", {
  timeout: 300000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D011");
  const ctx = await start(t, {players: 2, cardIds: ["D011", "E2E_SETUP_D011"], definitions: {E2E_SETUP_D011: setup}});
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("E2E_SETUP_D011") && !v.decision,
    idle, 300);
  view = await playOccupation(ctx, "E2E_SETUP_D011");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("D011") && !v.decision,
    idle, 300);
  view = await playMinor(ctx, "D011");
  assert.ok(view.public.players[0].played_cards.includes("D011"));
  assert.equal(view.public.players[0].lawn_fertilizer_size_one, true);
  view = await driveUntil(api, view,
    v => v.legal.includes("fencing") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision,
    idle, 300);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1]]}}});
  assert.equal(view.public.players[0].pastures[0].cells.length, 1);
  view = await driveUntil(api, view,
    v => v.legal.includes("sheep_market") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 &&
      (v.public.animal_accumulations?.sheep_market ?? 0) >= 3 && !v.decision,
    idle, 600);
  const accumulated = view.public.animal_accumulations.sheep_market;
  await ctx.reload();
  await ctx.openSpace("sheep_market");
  await page.locator("#animalPastures").fill("0:3");
  await page.locator("#discard").fill(String(accumulated - 3));
  const response = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(response.ok, true, response.text);
  assert.equal(response.view.public.players[0].pastures[0].quantity, 3,
    "a one-space pasture holds 3 sheep with D011");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].pastures[0].quantity, 3);
  });
  assert.deepEqual(errors, []);
});
