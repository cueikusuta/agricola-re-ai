"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A125: Priest grants 3 clay, 2 reed and 2 stone when played in a 2-room clay house", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A125", {clay: 6, reed: 6, food: 12});
  const ctx = await start(t, {cardIds: ["A125", "E2E_SETUP_A125"], definitions: {E2E_SETUP_A125: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A125");
  view = await drive(api, view, v => v.legal.includes("house_redevelopment") && !v.decision, v => idleAction(v));
  view = await api("/api/play", {
    space: "house_redevelopment",
    detail: {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}},
  });
  assert.equal(view.public.players[0].house, "clay");
  assert.equal(view.public.players[0].farm.filter(cell => cell.tile === "Room").length, 2,
    "the player lives in exactly two clay rooms");

  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  await reload();
  const before = view.public.players[0].supply;
  view = await playOccupation(ctx, "A125");
  const after = view.public.players[0];
  assert.ok(after.played_cards.includes("A125"));
  assert.equal(after.supply.clay, before.clay + 3, "A125 grants 3 clay");
  assert.equal(after.supply.reed, before.reed + 2, "A125 grants 2 reed");
  assert.equal(after.supply.stone, before.stone + 2, "A125 grants 2 stone");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.clay, after.supply.clay);
    assert.equal(loaded.public.players[0].supply.reed, after.supply.reed);
    assert.equal(loaded.public.players[0].supply.stone, after.supply.stone);
    assert.ok(loaded.public.players[0].played_cards.includes("A125"));
  });
  assert.deepEqual(errors, []);
});
