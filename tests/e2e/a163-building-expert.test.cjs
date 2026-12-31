"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("A163: Building Expert adds wood for the 1st worker and clay for the 2nd worker on Resource Market", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A163", {food: 10});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["A163", "E2E_SETUP_A163"],
    definitions: {E2E_SETUP_A163: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A163");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 && v.public.round <= 2, safe);
  view = await playOccupation(ctx, "A163", "lessons");
  assert.ok(view.public.players[0].played_cards.includes("A163"));

  view = await driveUntil(api, view,
    v => v.legal.includes("resource_market") && v.public.workers_placed[0] === 0, safe);
  const beforeFirst = view.public.players[0].supply;
  view = await api("/api/play", {space: "resource_market", detail: "None"});
  assert.equal(view.public.players[0].supply.wood, beforeFirst.wood + 1,
    "the 1st worker on Resource Market gains 1 wood");

  let ordinalTwo = null;
  for (let round = 0; round < 8 && !ordinalTwo && !view.public.finished; round++) {
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    if (view.harvest) {
      view = await driveUntil(api, view, v => v.public.workers_placed[0] === 0 && !v.harvest, safe);
      continue;
    }
    view = await driveUntil(api, view,
      v => v.public.workers_placed[0] === 0 && !v.harvest && !v.public.finished, safe);
    const first = safe(view);
    if (!first) break;
    view = await api("/api/play", {space: first[0], detail: first[1]});
    if (view.decision) continue;
    if (view.legal.includes("resource_market") && view.public.workers_placed[0] === 1) {
      const before = view.public.players[0].supply;
      const after = await api("/api/play", {space: "resource_market", detail: "None"});
      ordinalTwo = after.public.players[0].supply.clay - before.clay;
      view = after;
    }
  }
  assert.equal(ordinalTwo, 1, "the 2nd worker on Resource Market gains 1 clay");

  view = await driveUntil(api, view,
    v => !v.harvest && v.public.workers_placed[0] === 0 && !v.public.finished, safe);
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("A163"));
  });
  assert.deepEqual(errors, []);
});
