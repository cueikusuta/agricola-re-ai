"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, saveReload, start,
} = require("./support/verify-batch17.cjs");
const {richSetup} = require("./support/verify-batch19.cjs");

test("D023: Pioneering Spirit renovates in rounds 3-5 and grants a vegetable in rounds 6-8", {
  timeout: 360000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D023");
  const ctx = await start(t, {players: 2, cardIds: ["D023", "E2E_SETUP_D023"], definitions: {E2E_SETUP_D023: setup}});
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("E2E_SETUP_D023") && !v.decision,
    idle, 300);
  view = await playOccupation(ctx, "E2E_SETUP_D023");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("D023") && !v.decision,
    idle, 300);
  view = await playMinor(ctx, "D023");
  assert.ok(view.public.players[0].played_cards.includes("D023"));
  view = await driveUntil(api, view,
    v => v.public.round >= 3 && v.public.round <= 5 && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.legal.includes("pioneering_spirit") && !v.decision,
    idle, 600);
  assert.equal(view.public.players[0].house, "wood");
  await ctx.reload();
  await ctx.openSpace("pioneering_spirit");
  const renovated = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(renovated.ok, true, renovated.text);
  assert.equal(renovated.view.public.players[0].house, "clay",
    "rounds 3-5 perform a plain Renovation action");
  view = await driveUntil(api, renovated.view,
    v => v.public.round >= 6 && v.public.round <= 8 && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.legal.includes("pioneering_spirit") && !v.decision,
    idle, 700);
  const before = view.public.players[0].supply.vegetable;
  await ctx.reload();
  await ctx.openSpace("pioneering_spirit");
  await page.locator("#psKind").selectOption("vegetable");
  const gained = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(gained.ok, true, gained.text);
  assert.equal(gained.view.public.players[0].supply.vegetable, before + 1,
    "rounds 6-8 grant the chosen vegetable");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.vegetable, before + 1);
  });
  assert.deepEqual(errors, []);
});
