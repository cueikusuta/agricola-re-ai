"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, quietExcept, saveReload, setupOccupation, start,
} = require("./support/verify-batch13.cjs");

test("B144: Collier gains 1 wood afterClay Pit or Hollow and 1 extra reed after Clay Pit", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B144", {food: 20});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["B144", "E2E_SETUP_B144"],
    definitions: {E2E_SETUP_B144: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B144");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietExcept());
  view = await playOccupation(ctx, "B144");
  assert.ok(view.public.players[0].played_cards.includes("B144"));

  view = await driveUntil(api, view,
    v => v.legal.includes("clay_pit") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietExcept(["clay_pit"]), 400);
  const beforeClay = view.public.players[0].supply;
  view = await api("/api/play", {space: "clay_pit", detail: "None"});
  const afterClay = view.public.players[0].supply;
  assert.equal(afterClay.wood, beforeClay.wood + 1, "B144 adds 1 wood after Clay Pit");
  assert.equal(afterClay.reed, beforeClay.reed + 1, "B144 adds 1 reed after Clay Pit");

  view = await driveUntil(api, view,
    v => v.legal.includes("hollow") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietExcept(["hollow"]), 400);
  const beforeHollow = view.public.players[0].supply;
  view = await api("/api/play", {space: "hollow", detail: "None"});
  const afterHollow = view.public.players[0].supply;
  assert.equal(afterHollow.wood, beforeHollow.wood + 1, "B144 adds 1 wood after Hollow");
  assert.equal(afterHollow.reed, beforeHollow.reed, "Hollow adds no reed");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B144"));
    assert.equal(loaded.public.players[0].supply.wood, afterHollow.wood,
      "the B144 wood survives save/reload");
  });
  assert.deepEqual(errors, []);
});
