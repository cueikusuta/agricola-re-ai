"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("A161: Patch Caretaker grants 1 vegetable after the owner takes the same good twice in one work phase", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A161", {food: 10});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["A161", "E2E_SETUP_A161"],
    definitions: {E2E_SETUP_A161: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A161");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 && v.public.round <= 3, safe);
  view = await playOccupation(ctx, "A161", "lessons");
  assert.ok(view.public.players[0].played_cards.includes("A161"));

  view = await driveUntil(api, view,
    v => v.legal.includes("clay_pit") && v.public.workers_placed[0] === 0, safe);
  const firstRound = view.public.round;
  view = await api("/api/play", {space: "clay_pit", detail: "None"});
  assert.equal(view.public.round, firstRound, "the same work phase continues");
  assert.equal(view.public.workers_placed[0], 1, "the owner's first worker took clay");

  const vegetable = view.public.players[0].supply.vegetable;
  view = await driveUntil(api, view,
    v => v.legal.includes("hollow") && v.public.workers_placed[0] === 1, safe);
  view = await api("/api/play", {space: "hollow", detail: "None"});
  assert.equal(view.public.players[0].supply.vegetable, vegetable + 1,
    "taking clay a second time in the same work phase grants 1 vegetable");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("A161"));
    assert.equal(loaded.public.players[0].supply.vegetable, vegetable + 1);
  });
  assert.deepEqual(errors, []);
});
