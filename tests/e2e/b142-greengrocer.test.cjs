"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, quiet, saveReload, setupOccupation, start,
} = require("./support/verify-batch13.cjs");

test("B142: Greengrocer gains 1 extra vegetable whenever Grain Seeds is used", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B142", {food: 20});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["B142", "E2E_SETUP_B142"],
    definitions: {E2E_SETUP_B142: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B142");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet);
  view = await playOccupation(ctx, "B142");
  assert.ok(view.public.players[0].played_cards.includes("B142"));

  view = await driveUntil(api, view,
    v => v.legal.includes("grain_seeds") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet, 400);
  const vegetablesBefore = view.public.players[0].supply.vegetable;
  view = await api("/api/play", {space: "grain_seeds", detail: "None"});
  assert.equal(view.public.players[0].supply.vegetable, vegetablesBefore + 1,
    "B142 adds 1 vegetable after using Grain Seeds");
  const afterUse = view.public.players[0].supply.vegetable;

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B142"));
    assert.equal(loaded.public.players[0].supply.vegetable, afterUse,
      "the B142 vegetable survives save/reload");
  });
  assert.deepEqual(errors, []);
});
