"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, fieldCount, playOccupation, quietPick, saveReload, setupOccupation, start,
} = require("./support/verify-batch17.cjs");

test("C161: Potato Digger grants 1 vegetable for two unplanted fields on play", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C161", {food: 20});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["C161", "E2E_SETUP_C161"],
    definitions: {E2E_SETUP_C161: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C161");
  for (let round = 0; round < 2; round++) {
    view = await driveUntil(api, view,
      v => v.legal.includes("farmland") && v.public.active_player === 0 && !v.decision && !v.harvest,
      quietPick, 600);
    const cell = view.detail_hints.farmland.plow_cells[0];
    view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  }
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C161"),
    quietPick, 600);
  assert.equal(fieldCount(view.public.players[0]), 2, "two unplanted fields are plowed");
  const before = view.public.players[0].supply.vegetable;
  view = await playOccupation(ctx, "C161");
  assert.ok(view.public.players[0].played_cards.includes("C161"));
  assert.equal(view.public.players[0].supply.vegetable - before, 1,
    "2 unplanted fields grant 1 vegetable");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C161"));
    assert.equal(loaded.public.players[0].supply.vegetable, view.public.players[0].supply.vegetable);
  });
  assert.deepEqual(errors, []);
});
