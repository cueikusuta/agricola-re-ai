"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("B040: Brewery Pond adds 1 grain and 1 wood whenever the owner uses Fishing or Reed Bank", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B040", {food: 10});
  const second = {
    id: "E2E_OCC_B040", kind: "occupation", cost: [], points: 0,
    effects: [{OnPlayGain: {good: "clay", amount: 1}}],
  };
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B040", "E2E_SETUP_B040", "E2E_OCC_B040"],
    definitions: {E2E_SETUP_B040: setup, E2E_OCC_B040: second},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B040");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, safe);
  view = await playOccupation(ctx, "E2E_OCC_B040", "lessons");
  assert.equal(view.public.players[0].played_cards.length, 2, "two occupations are in play");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  view = await playMinor(ctx, "B040");
  assert.ok(view.public.players[0].played_cards.includes("B040"));
  assert.equal(view.standings.scores[0].categories.cards, -1, "printed -1 point");

  view = await driveUntil(api, view,
    v => v.legal.includes("fishing") && v.public.workers_placed[0] === 0, safe);
  const before = view.public.players[0].supply;
  view = await api("/api/play", {space: "fishing", detail: "None"});
  const after = view.public.players[0].supply;
  assert.equal(after.grain, before.grain + 1, "gains 1 grain");
  assert.equal(after.wood, before.wood + 1, "gains 1 wood");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B040"));
    assert.equal(loaded.public.players[0].supply.grain, after.grain);
    assert.equal(loaded.public.players[0].supply.wood, after.wood);
  });
  assert.deepEqual(errors, []);
});
