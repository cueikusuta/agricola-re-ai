"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A083: Shepherd's Crook places 2 sheep on a newly fenced 4-space pasture", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A083", {wood: 18, food: 8});
  const ctx = await start(t, {cardIds: ["A083", "E2E_SETUP_A083"], definitions: {E2E_SETUP_A083: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A083");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  view = await playMinor(ctx, "A083");
  assert.equal(view.public.players[0].supply.wood, 17, "A083 costs 1 wood");

  view = await drive(api, view, v => v.legal.includes("fencing") && !v.decision, v => idleAction(v));
  const cells = view.public.players[0].farm.map((c, i) => c.tile === "Empty" ? i : -1).filter(i => i >= 0).slice(0, 4);
  assert.equal(cells.length, 4);
  const woodBefore = view.public.players[0].supply.wood;
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [cells]}}});
  const after = view.public.players[0];
  assert.equal(after.fences.length, 10, "a 4-cell pasture uses 10 fence pieces");
  assert.equal(after.supply.wood, woodBefore - 10, "10 fences cost 10 wood");
  assert.equal(after.pastures[0].animal, "sheep");
  assert.equal(after.pastures[0].quantity, 2, "the new pasture immediately receives 2 sheep");
  await saveReload(ctx, loaded => {
    const restored = loaded.public.players[0];
    assert.ok(restored.played_cards.includes("A083"));
    assert.equal(restored.pastures[0].quantity, 2);
  });
  assert.deepEqual(errors, []);
});

test("A083: Shepherd's Crook does not place sheep on a pasture smaller than 4 spaces", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A083_SMALL", {wood: 18, food: 8});
  const ctx = await start(t, {cardIds: ["A083", "E2E_SETUP_A083_SMALL"], definitions: {E2E_SETUP_A083_SMALL: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A083_SMALL");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  view = await playMinor(ctx, "A083");
  view = await drive(api, view, v => v.legal.includes("fencing") && !v.decision, v => idleAction(v));
  const cell = view.public.players[0].farm.findIndex(c => c.tile === "Empty");
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[cell]]}}});
  const after = view.public.players[0];
  assert.equal(after.pastures[0].cells.length, 1);
  assert.equal(after.pastures[0].animal ?? null, null, "a 1-space pasture receives no sheep");
  assert.equal(after.pastures[0].quantity ?? 0, 0);
  assert.deepEqual(errors, []);
});
