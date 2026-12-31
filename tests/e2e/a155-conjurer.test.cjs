"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("A155: Conjurer gains 1 wood and 1 grain each time the owner uses Traveling Players", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A155", {food: 30});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["A155", "E2E_SETUP_A155"],
    definitions: {E2E_SETUP_A155: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A155");
  view = await playOccupation(ctx, "A155", "extra_lessons");
  assert.ok(view.public.players[0].played_cards.includes("A155"));

  view = await driveUntil(api, view, v => v.legal.includes("traveling_players"), safe);
  const before = view.public.players[0].supply;
  view = await api("/api/play", {space: "traveling_players", detail: "None"});
  const after = view.public.players[0].supply;
  assert.equal(after.wood - before.wood, 1, "Traveling Players grants 1 extra wood");
  assert.equal(after.grain - before.grain, 1, "Traveling Players grants 1 extra grain");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.wood, after.wood);
    assert.equal(loaded.public.players[0].supply.grain, after.grain);
    assert.ok(loaded.public.players[0].played_cards.includes("A155"));
  });
  assert.deepEqual(errors, []);
});
