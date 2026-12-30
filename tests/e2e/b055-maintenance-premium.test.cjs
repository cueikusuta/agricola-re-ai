"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("B055: Maintenance Premium pays 1 food per wood-space use from a 3 food card and refills on renovation", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B055", {wood: 16, clay: 8, reed: 6, food: 8});
  const second = {
    id: "E2E_OCC_B055", kind: "occupation", cost: [], points: 0,
    effects: [{OnPlayGain: {good: "clay", amount: 1}}],
  };
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B055", "E2E_SETUP_B055", "E2E_OCC_B055"],
    definitions: {E2E_SETUP_B055: setup, E2E_OCC_B055: second},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B055");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, safe);
  view = await playOccupation(ctx, "E2E_OCC_B055", "lessons");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  view = await playMinor(ctx, "B055");
  assert.ok(view.public.players[0].played_cards.includes("B055"));

  async function useForest(view) {
    view = await driveUntil(api, view,
      v => v.legal.includes("forest") && v.public.workers_placed[0] === 0, safe);
    const food = view.public.players[0].supply.food;
    const next = await api("/api/play", {space: "forest", detail: "None"});
    return {view: next, gain: next.public.players[0].supply.food - food};
  }
  for (let use = 1; use <= 3; use++) {
    const out = await useForest(view);
    view = out.view;
    assert.equal(out.gain, 1, `wood-space use ${use} takes 1 food from the card`);
  }
  const empty = await useForest(view);
  view = empty.view;
  assert.equal(empty.gain, 0, "the card holds only 3 food");

  view = await driveUntil(api, view,
    v => v.legal.includes("house_redevelopment") && v.public.workers_placed[0] === 0, safe);
  view = await api("/api/play", {
    space: "house_redevelopment",
    detail: {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}},
  });
  assert.equal(view.public.players[0].house, "clay", "the house is renovated");
  const refilled = await useForest(view);
  view = refilled.view;
  assert.equal(refilled.gain, 1, "the renovation restocks the card food");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B055"));
    assert.equal(loaded.public.players[0].house, "clay");
  });
  assert.deepEqual(errors, []);
});
