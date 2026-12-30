"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, saveReload, setupOccupation, start, quietPick,
} = require("./support/verify-batch16.cjs");

test("C050: Stable Yard gains 1 food per round not yet started with 3 stables and 3 pastures", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C050", {food: 20, wood: 20, reed: 6, clay: 6});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C050", "E2E_SETUP_C050"],
    definitions: {E2E_SETUP_C050: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C050");
  view = await driveUntil(api, view,
    v => v.legal.includes("fencing") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1], [2], [3]]}}});
  assert.equal(view.public.players[0].pastures.length, 3, "three pastures were built");

  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest &&
      (v.detail_hints?.farm_expansion?.stable_cells ?? []).length >= 3, quietPick, 400);
  const stables = view.detail_hints.farm_expansion.stable_cells.slice(0, 3);
  view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [], stables}}});
  assert.equal(view.public.players[0].farm.filter(c => c.stable).length, 3, "three stables were built");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  const round = view.public.round;
  const foodBefore = view.public.players[0].supply.food;
  view = await playMinor(ctx, "C050");
  assert.ok(view.public.players[0].played_cards.includes("C050"));
  assert.equal(view.public.players[0].card_points, 1, "C050 prints 1 point");
  assert.equal(view.public.players[0].supply.food, foodBefore + (14 - round),
    "C050 grants 1 food per round not yet started");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C050"));
  });
  assert.deepEqual(errors, []);
});
