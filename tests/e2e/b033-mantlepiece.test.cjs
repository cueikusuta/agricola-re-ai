"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, driveUntil, idle, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("B033: Mantlepiece scores one point per remaining round, costs 1 stone, and forbids renovation", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B033", {stone: 4, clay: 6, reed: 3, food: 12});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B033", "E2E_SETUP_B033"],
    definitions: {E2E_SETUP_B033: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B033");
  view = await driveUntil(api, view, v => v.legal.includes("house_redevelopment"), idle);
  view = await api("/api/play", {
    space: "house_redevelopment",
    detail: {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}},
  });
  assert.equal(view.public.players[0].house, "clay", "the house is renovated to clay");
  assert.ok(view.legal.includes("house_redevelopment") || view.public.round < 14);

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  const round = view.public.round;
  const stoneBefore = view.public.players[0].supply.stone;
  const remainingRounds = 14 - round;
  view = await playMinor(ctx, "B033");
  assert.ok(view.public.players[0].played_cards.includes("B033"));
  assert.equal(view.public.players[0].supply.stone, stoneBefore - 1, "the stone cost is paid");
  assert.equal(view.standings.scores[0].categories.bonus_points, remainingRounds,
    "one point per complete round left");
  assert.equal(view.standings.scores[0].categories.cards, -3, "the printed -3 points apply");
  assert.ok(!view.legal.includes("house_redevelopment"),
    "renovation is no longer offered once the Mantlepiece is in play");
  // The clay house and the stone in supply would allow the second renovation,
  // so the refusal comes from B033 rather than from missing materials.
  const renovate = await ctx.page.request.post(new URL("/api/play", BASE).href, {
    data: {space: "house_redevelopment", detail: {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}}},
  });
  assert.equal(renovate.ok(), false, "the renovation action is rejected");
  assert.match(await renovate.text(), /renovation is forbidden by a played card/);
  assert.equal(view.public.players[0].house, "clay", "the house stays clay");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B033"));
    assert.equal(loaded.standings.scores[0].categories.bonus_points, remainingRounds);
    assert.ok(!loaded.legal.includes("house_redevelopment"));
  });
  assert.deepEqual(errors, []);
});
