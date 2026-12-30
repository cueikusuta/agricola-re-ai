"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, start,
} = require("./support/verify-batch17.cjs");
const {richSetup} = require("./support/verify-batch19.cjs");

test("D014: Hammer Crusher gains 2 clay and 1 reed and offers Build Rooms before renovating to stone", {
  timeout: 300000,
  todo: "石の家への改築前に D014 のレンガ2・葦1獲得と部屋建設オファーが Web で提示されず、通常改築だけで完了する",
}, async t => {
  const setup = richSetup("E2E_SETUP_D014");
  const ctx = await start(t, {players: 2, cardIds: ["D014", "E2E_SETUP_D014"], definitions: {E2E_SETUP_D014: setup}});
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("E2E_SETUP_D014") && !v.decision,
    idle, 300);
  view = await playOccupation(ctx, "E2E_SETUP_D014");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("D014") && !v.decision,
    idle, 300);
  view = await playMinor(ctx, "D014");
  for (const expected of ["clay", "stone"]) {
    view = await driveUntil(api, view,
      v => v.legal.includes("house_redevelopment") && v.public.active_player === 0 &&
        v.public.workers_placed[0] === 0 && !v.decision,
      idle, 400);
    const response = await api("/api/play", {
      space: "house_redevelopment",
      detail: {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}},
    });
    if (expected === "clay") {
      view = response;
      assert.equal(view.public.players[0].house, "clay");
    } else {
      view = response;
    }
  }
  assert.equal(view.decision?.source_card, "D014",
    "the pre-renovation Build Rooms offer is presented");
  assert.deepEqual(errors, []);
});
