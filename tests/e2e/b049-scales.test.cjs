"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, safe, saveReload, start,
} = require("./support/verify-batch7.cjs");

test("B049: Scales costs 1 wood and pays 2 food when improvements and occupations become equal", {
  timeout: 180000,
}, async t => {
  const occ = {
    id: "E2E_OCC_B049", kind: "occupation", cost: [], points: 0,
    effects: [{OnPlayGain: {good: "clay", amount: 1}}],
  };
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B049", "E2E_OCC_B049"],
    definitions: {E2E_OCC_B049: occ},
  });
  const {api, errors} = ctx;
  let view = await api("/api/play", {space: "forest", detail: "None"});
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);

  const foodBeforePlay = view.public.players[0].supply.food;
  const woodBeforePlay = view.public.players[0].supply.wood;
  assert.equal(view.public.players[0].played_cards.length, 0, "no occupation is in play yet");
  view = await playMinor(ctx, "B049");
  assert.ok(view.public.players[0].played_cards.includes("B049"));
  assert.equal(view.public.players[0].supply.wood, woodBeforePlay - 1, "pays 1 wood");
  assert.equal(view.public.players[0].supply.food, foodBeforePlay, "1 improvement and 0 occupations do not pay");

  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, safe);
  const foodBeforeOcc = view.public.players[0].supply.food;
  view = await playOccupation(ctx, "E2E_OCC_B049", "lessons");
  assert.equal(view.public.players[0].supply.food, foodBeforeOcc + 2,
    "1 improvement and 1 occupation pay 2 food");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B049"));
    assert.equal(loaded.public.players[0].supply.food, foodBeforeOcc + 2);
  });
  assert.deepEqual(errors, []);
});
