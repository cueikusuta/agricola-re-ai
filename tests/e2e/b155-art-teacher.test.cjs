"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, quiet, saveReload, setupOccupation, start,
} = require("./support/verify-batch13.cjs");

test("B155: Art Teacher grants 1 wood and 1 reed on play", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B155", {food: 20});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B155", "E2E_SETUP_B155"],
    definitions: {E2E_SETUP_B155: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B155");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet);
  const before = view.public.players[0].supply;
  view = await playOccupation(ctx, "B155");
  const after = view.public.players[0].supply;
  assert.equal(after.wood, before.wood + 1, "B155 grants 1 wood on play");
  assert.equal(after.reed, before.reed + 1, "B155 grants 1 reed on play");
  assert.ok(view.public.players[0].played_cards.includes("B155"));

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B155"));
    assert.equal(loaded.public.players[0].supply.wood, after.wood,
      "the B155 resources survive save/reload");
  });
  assert.deepEqual(errors, []);
});
