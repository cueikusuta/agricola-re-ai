"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, safe, setupOccupation, start,
} = require("./support/verify-batch7.cjs");
const {readGame} = require("./support/verify-batch10.cjs");

// Known gap: B089 prints "may build 1 stable for 1 wood" at the round start
// in a stone house. The Web never offers that optional build; the engine
// builds the stable automatically when the conditions hold.
test("B089: Groom gains 1 wood on play, then offers the optional stone-house stable in the browser", {
  timeout: 300000,
  todo: "B089's optional stone-house stable build is applied automatically with decision null",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B089", {wood: 8, clay: 4, reed: 8, stone: 6, food: 30});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B089", "E2E_SETUP_B089"],
    definitions: {E2E_SETUP_B089: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B089");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, safe);
  const beforePlay = view.public.players[0];
  view = await playOccupation(ctx, "B089", "lessons");
  assert.ok(view.public.players[0].played_cards.includes("B089"));
  assert.equal(view.public.players[0].supply.wood, beforePlay.supply.wood + 1,
    "Groom immediately gains 1 wood when played");

  const renovate = {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}};
  for (const expectedHouse of ["clay", "stone"]) {
    view = await driveUntil(api, view,
      v => v.legal.includes("house_redevelopment") && v.public.workers_placed[0] === 0 &&
        !v.decision && !v.harvest, safe, 500);
    view = await api("/api/play", {space: "house_redevelopment", detail: renovate});
    assert.equal(view.public.players[0].house, expectedHouse, `renovated to a ${expectedHouse} house`);
  }
  const beforeRound = await readGame(ctx);
  const stablesBefore = beforeRound.public.players[0].farm.filter(cell => cell.stable).length;
  const round = view.public.round;
  view = await driveUntil(api, view, v => v.public.round > round && !v.decision, safe, 500);
  const afterRound = await readGame(ctx);
  const stablesAfter = afterRound.public.players[0].farm.filter(cell => cell.stable).length;
  assert.equal(stablesAfter, stablesBefore + 1,
    "observed: a stable is built automatically at the stone-house round start");
  assert.ok(view.decision, "the printed optional stone-house stable build must be offered as a choice");
  assert.deepEqual(errors, []);
});
