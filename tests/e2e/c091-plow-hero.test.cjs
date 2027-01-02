"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, saveReload, setupOccupation, start, quietPick, emptyCell, fieldCount,
} = require("./support/verify-batch16.cjs");

test("C091: Plow Hero lets the first worker of a round pay 1 food to plow an extra field", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C091", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C091", "E2E_SETUP_C091"],
    definitions: {E2E_SETUP_C091: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C091");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C091"),
    quietPick, 400);
  view = await playOccupation(ctx, "C091");
  assert.ok(view.public.players[0].played_cards.includes("C091"), "C091 was played");
  view = await driveUntil(api, view,
    v => v.legal.includes("farmland") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  const fieldsBefore = fieldCount(view.public.players[0]);
  const foodBefore = view.public.players[0].supply.food;
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell: emptyCell(view)}}});
  assert.ok(view.decision, "C091 offers the optional paid additional plow");
  assert.equal(view.decision.type, "paid_plow");
  assert.equal(view.decision.source_card, "C091");

  const resolved = await api("/api/decision", {
    paid_plow: true, decision_id: view.decision.decision_id, cell: view.decision.valid_sites[0],
  });
  const owner = resolved.public.players[0];
  assert.equal(resolved.decision, null);
  assert.equal(fieldCount(owner), fieldsBefore + 2, "C091 plows one extra field");
  assert.equal(owner.supply.food, foodBefore - 1, "C091 charges 1 food for the extra field");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C091"));
    assert.equal(fieldCount(loaded.public.players[0]), fieldsBefore + 2);
  });
  assert.deepEqual(errors, []);
});
