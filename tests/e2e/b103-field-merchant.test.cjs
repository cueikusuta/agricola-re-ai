"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch11.cjs");

test("B103: Field Merchant gains 1 wood and 1 reed on play, and gains 1 food when declining the minor action", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B103", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B103", "E2E_SETUP_B103"],
    definitions: {E2E_SETUP_B103: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B103");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  const before = view.public.players[0].supply;
  view = await playOccupation(ctx, "B103");
  assert.ok(view.public.players[0].played_cards.includes("B103"));
  const after = view.public.players[0].supply;
  assert.equal(after.wood, before.wood + 1, "+1 wood on play");
  assert.equal(after.reed, before.reed + 1, "+1 reed on play");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 1 &&
      v.public.active_player === 0 && !v.decision, safe);
  const foodBefore = view.public.players[0].supply.food;
  view = await api("/api/play", {space: "meeting_place", detail: "None"});
  assert.equal(view.public.players[0].supply.food, foodBefore + 1,
    "declining the minor improvement action gives 1 food");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B103"));
  });
  assert.deepEqual(errors, []);
});
