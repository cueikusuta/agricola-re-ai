"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, saveReload, setupOccupation, start, quietPick, animalCount,
} = require("./support/verify-batch16.cjs");

test("C083: Early Cattle gains 2 cattle when played and costs 3 points", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C083", {food: 20, wood: 4});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C083", "E2E_SETUP_C083"],
    definitions: {E2E_SETUP_C083: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C083");
  view = await driveUntil(api, view,
    v => v.legal.includes("fencing") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && !v.public.players[0].pastures.length,
    quietPick, 400);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1]]}}});
  assert.equal(view.public.players[0].pastures.length, 1, "a one-cell pasture was built");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await playMinor(ctx, "C083");
  const player = view.public.players[0];
  assert.ok(player.played_cards.includes("C083"));
  assert.equal(player.card_points, -3, "C083 prints -3 points");
  assert.equal(animalCount(player, "cattle"), 2, "C083 grants 2 cattle");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C083"));
    assert.equal(animalCount(loaded.public.players[0], "cattle"), 2);
  });
  assert.deepEqual(errors, []);
});
