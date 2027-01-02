"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, start,
} = require("./support/verify-batch17.cjs");
const {richSetup} = require("./support/verify-batch19.cjs");

test("D015: Clay Supports allows the printed clay room substitution", {
  timeout: 300000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D015");
  const ctx = await start(t, {players: 2, cardIds: ["D015", "E2E_SETUP_D015"], definitions: {E2E_SETUP_D015: setup}});
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("E2E_SETUP_D015") && !v.decision,
    idle, 300);
  view = await playOccupation(ctx, "E2E_SETUP_D015");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("D015") && !v.decision,
    idle, 300);
  view = await playMinor(ctx, "D015");
  view = await driveUntil(api, view,
    v => v.legal.includes("house_redevelopment") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision,
    idle, 400);
  view = await api("/api/play", {
    space: "house_redevelopment",
    detail: {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}},
  });
  assert.equal(view.public.players[0].house, "clay");
  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision,
    idle, 400);
  const before = view.public.players[0];
  const cell = view.detail_hints.farm_expansion.room_cells[0];
  assert.ok(view.detail_hints.farm_expansion.clay_supports, "the D015 substitute is offered in the Web form");
  await ctx.reload();
  await ctx.openSpace("farm_expansion");
  await page.locator("#rooms").fill(String(cell));
  await page.locator("#roomTender" + cell).selectOption("d015");
  const response = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(response.ok, true, response.text);
  const after = response.view.public.players[0];
  assert.equal(after.supply.clay - before.supply.clay, -2, "the substituted clay cost is paid");
  assert.equal(after.supply.wood - before.supply.wood, -1, "the substituted wood cost is paid");
  assert.equal(after.supply.reed - before.supply.reed, -1, "the substituted reed cost is paid");
  assert.deepEqual(errors, []);
});
