"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, saveReload, setupOccupation, start, quietPick, emptyCell, fieldCount,
} = require("./support/verify-batch16.cjs");

test("C090: Field Watchman offers an additional plow after using Grain Seeds", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C090", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C090", "E2E_SETUP_C090"],
    definitions: {E2E_SETUP_C090: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C090");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C090"),
    quietPick, 400);
  view = await playOccupation(ctx, "C090");
  assert.ok(view.public.players[0].played_cards.includes("C090"), "C090 was played");
  view = await driveUntil(api, view,
    v => v.legal.includes("grain_seeds") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  const fieldsBefore = fieldCount(view.public.players[0]);
  view = await api("/api/play", {space: "grain_seeds", detail: "None"});
  assert.ok(view.decision, "C090 offers the optional additional plow");
  assert.equal(view.decision.type, "additional_plow");
  assert.equal(view.decision.source_card, "C090");

  const cell = emptyCell(view);
  const resolved = await api("/api/decision", {
    paid_plow: true, decision_id: view.decision.decision_id, cell,
  });
  assert.equal(resolved.decision, null);
  assert.equal(fieldCount(resolved.public.players[0]), fieldsBefore + 1,
    "C090 plows 1 additional field for free");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C090"));
    assert.equal(fieldCount(loaded.public.players[0]), fieldsBefore + 1);
  });
  assert.deepEqual(errors, []);
});
