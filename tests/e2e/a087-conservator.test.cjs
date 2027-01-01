"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A087: Conservator allows a wooden house to be renovated straight to stone at normal cost", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A087", {stone: 2, reed: 1, food: 6});
  const ctx = await start(t, {cardIds: ["A087", "E2E_SETUP_A087"], definitions: {E2E_SETUP_A087: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A087");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  await reload();
  view = await playOccupation(ctx, "A087");
  assert.ok(view.public.players[0].played_cards.includes("A087"));
  assert.equal(view.public.players[0].house, "wood");

  view = await drive(api, view, v => v.legal.includes("house_redevelopment") && !v.decision, v => idleAction(v));
  const before = view.public.players[0];
  assert.equal(before.supply.stone, 2);
  view = await api("/api/play", {
    space: "house_redevelopment",
    detail: {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}},
  });
  const after = view.public.players[0];
  assert.equal(after.house, "stone", "the wooden house is renovated directly to stone");
  assert.equal(after.supply.stone, 0, "the normal 2-stone renovation cost is paid");
  assert.equal(after.supply.reed, 0, "the normal 1-reed renovation cost is paid");
  await saveReload(ctx, loaded => {
    const restored = loaded.public.players[0];
    assert.equal(restored.house, "stone");
    assert.ok(restored.played_cards.includes("A087"));
  });
  assert.deepEqual(errors, []);
});
