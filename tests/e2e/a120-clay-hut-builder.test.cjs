"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A120: Clay Hut Builder places 2 clay on the next 5 round spaces after leaving the wooden house", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A120", {clay: 6, reed: 6, food: 12});
  const ctx = await start(t, {cardIds: ["A120", "E2E_SETUP_A120"], definitions: {E2E_SETUP_A120: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A120");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  await reload();
  view = await playOccupation(ctx, "A120");
  assert.ok(view.public.players[0].played_cards.includes("A120"));
  assert.equal(view.public.players[0].house, "wood");

  view = await drive(api, view, v => v.legal.includes("house_redevelopment") && !v.decision, v => idleAction(v));
  const round = view.public.round;
  view = await api("/api/play", {
    space: "house_redevelopment",
    detail: {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}},
  });
  const afterBuild = view.public.players[0];
  assert.equal(afterBuild.house, "clay", "the house is no longer wooden");
  for (const offset of [1, 2, 3, 4, 5]) {
    const target = round + offset;
    if (target > 14) continue;
    const entry = afterBuild.round_space_deliveries[String(target)]?.[0];
    assert.equal(entry?.card_id, "A120", `round ${target} carries A120's clay`);
    assert.deepEqual(entry.payload, {good: {good: "clay", amount: 2}});
  }
  const clayAfterBuild = afterBuild.supply.clay;
  view = await drive(api, view, v => v.public.round === round + 1 && !v.decision, v => idleAction(v));
  assert.equal(view.public.players[0].supply.clay, clayAfterBuild + 2,
    "the round-start delivery grants 2 clay");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.clay, view.public.players[0].supply.clay);
    assert.deepEqual(loaded.public.players[0].round_space_deliveries[String(round + 2)]?.[0],
      afterBuild.round_space_deliveries[String(round + 2)]?.[0],
      "the remaining A120 clay reservations survive save and reload");
    assert.ok(loaded.public.players[0].played_cards.includes("A120"));
  });
  assert.deepEqual(errors, []);
});
