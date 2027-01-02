"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, playMinor, playOccupation, saveReload, start,
} = require("./support/verify-batch17.cjs");
const {richSetup} = require("./support/verify-batch19.cjs");

test("D012: Milking Place gains 1 food in each harvest feeding phase", {
  timeout: 300000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D012");
  const ctx = await start(t, {players: 2, cardIds: ["D012", "E2E_SETUP_D012"], definitions: {E2E_SETUP_D012: setup}});
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("E2E_SETUP_D012") && !v.decision,
    idle, 300);
  view = await playOccupation(ctx, "E2E_SETUP_D012");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("D012") && !v.decision,
    idle, 300);
  view = await playMinor(ctx, "D012");
  assert.ok(view.public.players[0].played_cards.includes("D012"));
  assert.equal(view.public.players[0].card_points, 1, "D012 prints 1 point");
  let current = view;
  for (let step = 0; step < 300; step++) {
    if (current.harvest?.phase === "feeding") break;
    if (current.harvest) { current = await finishHarvest(api, current); continue; }
    assert.equal(current.decision, null, "no decision interrupts setup");
    const action = idle(current);
    assert.ok(action, "no idle action at round " + current.public.round);
    current = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(current.harvest?.phase, "feeding", "the feeding phase is reached");
  const before = current.public.players[0];
  const finished = await finishHarvest(api, current);
  const after = finished.public.players[0];
  assert.equal(finished.harvest ?? null, null);
  assert.equal(after.supply.food - before.supply.food, 1 - before.family * 2,
    "1 food is gained on top of the 2-food-per-family feeding cost");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
  });
  assert.deepEqual(errors, []);
});
