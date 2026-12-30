"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, emptyCells, fieldCells, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch14.cjs");

const occupied = (view, space) => (view.public.space_occupants?.[space] ?? 0) > 0;

test("B130: Full Peasant pays 1 food to move the same person from Grain Utilization to Fencing", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B130", {food: 20, wood: 10, reed: 4, grain: 2}, [
    {OnPlayPlowField: {fields: 1, adjacent: false, vegetable_only: false}},
  ]);
  const ctx = await start(t, {
    players: 3,
    cardIds: ["B130", "E2E_SETUP_B130"],
    definitions: {E2E_SETUP_B130: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B130");
  view = await driveQuiet(ctx, view,
    v => v.public.round === 2 && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.legal.includes("lessons") &&
      !v.decision && !v.harvest);
  view = await playOccupation(ctx, "B130");
  assert.ok(view.public.players[0].played_cards.includes("B130"));

  view = await driveQuiet(ctx, view,
    v => v.public.round >= 3 && v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("grain_utilization") && !occupied(v, "fencing"));
  const before = view.public.players[0];
  const field = fieldCells(before)[0];
  const workersBefore = view.public.workers_placed[0];
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {Sow: {plantings: [{cell: field, crop: "grain", extra: false}], bake: 0}},
  });
  assert.equal(view.decision?.type, "b130_fences", "the Web offers the B130 sibling space");
  assert.equal(view.decision?.source_card, "B130");
  assert.equal(view.public.workers_placed[0], workersBefore + 1,
    "only one person was placed so far");

  const pastureCell = emptyCells(view.public.players[0])[0];
  const answered = await api("/api/decision", {
    decision_id: view.decision.decision_id,
    detail: {Fence: {pastures: [[pastureCell]]}},
  });
  assert.equal(answered.decision ?? null, null, "the B130 offer is consumed");
  const after = answered.public.players[0];
  assert.equal(after.supply.food, before.supply.food - 1, "B130 charges 1 food");
  assert.equal(after.pastures.length, 1, "the same person built a pasture");
  assert.equal(answered.public.workers_placed[0], workersBefore + 1,
    "the same person moved to the sibling space");
  assert.equal(occupied(answered, "fencing"), true, "Fencing is occupied");
  assert.equal(occupied(answered, "grain_utilization"), false,
    "the person left Grain Utilization");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B130"));
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
    assert.equal(loaded.public.players[0].pastures.length, 1);
  });
  assert.deepEqual(errors, []);
});
