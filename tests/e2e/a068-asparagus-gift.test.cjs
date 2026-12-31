"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A068: Asparagus Gift grants 1 vegetable when a fence action builds at least the current round's number of fences", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A068", {wood: 12, food: 12});
  const ctx = await start(t, {cardIds: ["A068", "E2E_SETUP_A068"], definitions: {E2E_SETUP_A068: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A068");
  view = await drive(api, view, v => v.legal.includes("farmland") && !v.decision, v => idleAction(v));
  const cell = view.public.players[0].farm.findIndex(c => c.tile === "Empty");
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  view = await playMinor(ctx, "A068");
  assert.ok(view.public.players[0].played_cards.includes("A068"));

  view = await drive(api, view,
    v => v.legal.includes("fencing") && !v.decision && v.public.round >= 4,
    v => idleAction(v));
  const round = view.public.round;
  const before = view.public.players[0].supply.vegetable;
  const woodBefore = view.public.players[0].supply.wood;
  assert.equal(round, 4, "a 4-fence pasture matches the current round");
  const pastureCell = view.public.players[0].farm.findIndex((c, i) => i !== cell && c.tile === "Empty" && !c.stable);
  assert.ok(pastureCell >= 0, "another empty cell is available for the pasture");
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[pastureCell]]}}});
  const after = view.public.players[0];
  assert.equal(after.fences.length, 4);
  assert.equal(after.supply.wood, woodBefore - 4, "four fences cost four wood");
  assert.equal(after.supply.vegetable, before + 1,
    "building 4 fences in round 4 triggers A068's 1 vegetable");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.vegetable, after.supply.vegetable);
    assert.ok(loaded.public.players[0].played_cards.includes("A068"));
  });
  assert.deepEqual(errors, []);
});
