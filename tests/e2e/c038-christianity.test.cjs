"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, saveReload, setupOccupation, start, idle,
} = require("./support/verify-batch12.cjs");

test("C038: Christianity gives every other player 1 food when played with exactly one sheep", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C038", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C038", "E2E_SETUP_C038"],
    definitions: {E2E_SETUP_C038: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C038");

  view = await driveUntil(api, view,
    v => v.legal.includes("sheep_market") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest &&
      (v.public.animal_accumulations?.sheep_market ?? 0) >= 1, idle, 400);
  const sheep = view.public.animal_accumulations.sheep_market;
  view = await api("/api/play", {
    space: "sheep_market",
    detail: {Animals: {
      animal: "sheep", to_pastures: [], to_stables: [], pet: true,
      cook: 0, discard: sheep - 1, to_cards: [],
    }},
  });
  assert.equal(view.public.players[0].pet, "sheep", "the owner keeps exactly one sheep at home");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, idle, 400);
  const otherBefore = view.public.players[1].supply.food;
  const ownBefore = view.public.players[0].supply.food;
  view = await playMinor(ctx, "C038");
  assert.ok(view.public.players[0].played_cards.includes("C038"));
  assert.equal(view.public.players[1].supply.food, otherBefore + 1,
    "C038 gives every other player 1 food on play");
  assert.equal(view.public.players[0].supply.food, ownBefore,
    "the owner does not gain food from C038");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C038"));
    assert.equal(loaded.public.players[0].pet, "sheep");
  });
  assert.deepEqual(errors, []);
});
