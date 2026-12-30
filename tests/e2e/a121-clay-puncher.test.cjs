"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A121: Clay Puncher gains 1 clay on play and after using Lessons or Clay Pit", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A121", {food: 12});
  const ctx = await start(t, {cardIds: ["A121", "E2E_SETUP_A121"], definitions: {E2E_SETUP_A121: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A121");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  await reload();
  const clayBeforePlay = view.public.players[0].supply.clay;
  view = await playOccupation(ctx, "A121");
  const afterPlay = view.public.players[0];
  assert.ok(afterPlay.played_cards.includes("A121"));
  assert.ok(afterPlay.supply.clay >= clayBeforePlay + 1, "playing A121 grants at least 1 clay");

  view = await drive(api, view,
    v => v.legal.includes("clay_pit") && !v.decision,
    v => idleAction(v));
  const pile = view.public.accumulations.clay_pit;
  const before = view.public.players[0].supply.clay;
  view = await api("/api/play", {space: "clay_pit", detail: "None"});
  const after = view.public.players[0];
  assert.equal(after.supply.clay, before + pile + 1,
    `using Clay Pit grants its ${pile} clay plus 1 extra clay from A121`);
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.clay, after.supply.clay);
    assert.ok(loaded.public.players[0].played_cards.includes("A121"));
  });
  assert.deepEqual(errors, []);
});
