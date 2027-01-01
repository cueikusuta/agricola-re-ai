"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch21.cjs");

// D143 木材裁断師 (Tree Cutter): each time the owner takes 3 or more of the
// same non-wood good (food counts) from an accumulation space, gain 1 wood.
test("D143: taking 3 food from Fishing also grants the printed extra wood", {
  timeout: 300000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D143");
  const ctx = await start(t, {
    players: 3,
    cardIds: ["D143", "E2E_SETUP_D143"],
    definitions: {E2E_SETUP_D143: setup},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D143"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D143");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("D143") && !v.decision && !v.harvest,
    idle, 600);
  view = await playOccupation(ctx, "D143");
  assert.ok(view.public.players[0].played_cards.includes("D143"));
  view = await driveUntil(api, view,
    v => v.legal.includes("fishing") && v.public.active_player === 0 &&
      (v.public.accumulations?.fishing ?? 0) >= 3 && !v.decision && !v.harvest,
    idle, 800);
  const pile = view.public.accumulations.fishing;
  const before = view.public.players[0].supply;
  view = await api("/api/play", {space: "fishing", detail: "None"});
  const after = view.public.players[0].supply;
  assert.equal(after.food - before.food, pile, "the accumulated food is taken as usual");
  assert.equal(after.wood - before.wood, 1,
    "taking at least 3 of the same non-wood good grants the extra wood");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D143"));
    assert.equal(loaded.public.players[0].supply.wood, after.wood);
  });
  assert.deepEqual(errors, []);
});
