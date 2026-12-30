"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, filler, finishHarvest, playMinor, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch20.cjs");

test("D052: Rolling Pin gains 1 food at returning home when clay exceeds wood", {
  timeout: 300000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D052");
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D052", "E2E_SETUP_D052"],
    definitions: {E2E_SETUP_D052: setup},
  });
  const {api, errors} = ctx;
  const keepWoodClay = filler([
    "lessons", "meeting_place", "forest", "copse", "grove", "clay_pit", "hollow",
  ]);
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("E2E_SETUP_D052") && !v.decision,
    keepWoodClay, 300);
  view = await playOccupation(ctx, "E2E_SETUP_D052");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.round === 1 && v.hand.includes("D052") && !v.decision,
    keepWoodClay, 300);
  view = await playMinor(ctx, "D052");
  const owner = view.public.players[0];
  assert.ok(owner.played_cards.includes("D052"));
  let current = view;
  let prevFood = null;
  for (let step = 0; step < 400 && !current.harvest; step++) {
    assert.equal(current.decision ?? null, null, "no decision interrupts the setup rounds");
    assert.equal(current.public.finished, false, "the game ends after round 4");
    assert.ok(current.public.round <= 4, "the first harvest starts in round 4");
    prevFood = current.public.players[0].supply.food;
    const action = keepWoodClay(current);
    assert.ok(action, `no filler action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(current.harvest, "the round-4 harvest begins");
  const withPin = current.public.players[0];
  assert.ok(withPin.supply.clay > withPin.supply.wood, "clay exceeds wood at returning home");
  view = await finishHarvest(api, current);
  assert.equal(view.public.round, 5);
  assert.equal(view.public.players[0].supply.food, prevFood - 3,
    "Rolling Pin grants 1 food before feeding pays 4 food (2 per family member)");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D052"));
    assert.equal(loaded.public.players[0].supply.food, prevFood - 3);
  });
  assert.deepEqual(errors, []);
});
