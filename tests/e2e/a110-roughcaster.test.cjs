"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A110: Roughcaster grants 3 food for building a clay room and renovating to a stone house", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A110", {clay: 12, reed: 8, stone: 4, food: 12});
  const ctx = await start(t, {cardIds: ["A110", "E2E_SETUP_A110"], definitions: {E2E_SETUP_A110: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A110");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  await reload();
  view = await playOccupation(ctx, "A110");
  assert.ok(view.public.players[0].played_cards.includes("A110"));

  view = await drive(api, view, v => v.legal.includes("house_redevelopment") && !v.decision, v => idleAction(v));
  view = await api("/api/play", {
    space: "house_redevelopment",
    detail: {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}},
  });
  assert.equal(view.public.players[0].house, "clay", "the house is clay before building a clay room");

  view = await drive(api, view, v => v.legal.includes("farm_expansion") && !v.decision, v => idleAction(v));
  const cell = view.public.players[0].farm.findIndex(item => item.tile === "Empty");
  const beforeRoom = view.public.players[0].supply.food;
  view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [cell], stables: []}}});
  assert.equal(view.public.players[0].supply.food, beforeRoom + 3, "building a clay room grants 3 food");

  view = await drive(api, view, v => v.legal.includes("house_redevelopment") && !v.decision, v => idleAction(v));
  const beforeRenovate = view.public.players[0].supply.food;
  view = await api("/api/play", {
    space: "house_redevelopment",
    detail: {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}},
  });
  const after = view.public.players[0];
  assert.equal(after.house, "stone", "the clay house is renovated to stone");
  assert.equal(after.supply.food, beforeRenovate + 3, "renovating clay to stone grants 3 food");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].house, "stone");
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
    assert.ok(loaded.public.players[0].played_cards.includes("A110"));
  });
  assert.deepEqual(errors, []);
});
