"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, setupOccupation, start, quietPick,
} = require("./support/verify-batch16.cjs");

test("C087: Mason offers building the stored stone room for free in a 4-room stone house", {
  timeout: 360000,
  todo: "C087's stored stone room and any-time free build are not offered by the Web; playing it in a 4-room stone house returns decision null with no free action hint",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C087", {food: 30, wood: 10, clay: 30, reed: 12, stone: 12});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C087", "E2E_SETUP_C087"],
    definitions: {E2E_SETUP_C087: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C087");
  const renovate = async () => {
    view = await driveUntil(api, view,
      v => v.legal.includes("house_redevelopment") && v.public.workers_placed[0] === 0 &&
        v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 500);
    view = await api("/api/play", {
      space: "house_redevelopment",
      detail: {RenovateDetailed: {bonus_improvement: null, instant_baking: [], purchase_mode: "Auto", pastures: [], occupancy: null}},
    });
  };
  await renovate();
  assert.equal(view.public.players[0].house, "clay");
  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest &&
      (v.detail_hints?.farm_expansion?.room_cells ?? []).length >= 2, quietPick, 500);
  const rooms = view.detail_hints.farm_expansion.room_cells.slice(0, 2);
  view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms, stables: []}}});
  assert.equal(view.public.players[0].farm.filter(c => c.tile === "Room").length, 4, "4 rooms");
  await renovate();
  assert.equal(view.public.players[0].house, "stone");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C087"),
    quietPick, 500);
  view = await playOccupation(ctx, "C087");
  assert.ok(view.public.players[0].played_cards.includes("C087"));
  assert.ok(view.decision || (view.free_action_hints?.exchanges ?? []).length > 0,
    "C087 must offer building its stored stone room for free");
  assert.deepEqual(errors, []);
});
