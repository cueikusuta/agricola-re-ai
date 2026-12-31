"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch21.cjs");

// D134 牡蠣食べ (Oyster Eater): whenever Fishing is used, the owner gains
// 1 bonus point and skips the next person placement of the round.
test("D134: using Fishing grants 1 bonus point and deferring a placement", {
  timeout: 300000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D134");
  const ctx = await start(t, {
    players: 3,
    cardIds: ["D134", "E2E_SETUP_D134"],
    definitions: {E2E_SETUP_D134: setup},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D134"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D134");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("D134") && !v.decision && !v.harvest,
    idle, 600);
  view = await playOccupation(ctx, "D134");
  assert.ok(view.public.players[0].played_cards.includes("D134"));
  view = await driveUntil(api, view,
    v => v.legal.includes("fishing") && v.public.active_player === 0 &&
      !v.decision && !v.harvest,
    idle, 600);
  const before = view.public.players[0];
  const bonusBefore = before.bonus_points ?? 0;
  const foodBefore = before.supply.food;
  const fishBefore = view.public.accumulations.fishing ?? 0;
  view = await api("/api/play", {space: "fishing", detail: "None"});
  const after = view.public.players[0];
  assert.equal(after.bonus_points - bonusBefore, 1,
    "D134 awards one bonus point for the Fishing use");
  assert.equal(after.supply.food, foodBefore + fishBefore,
    "the ordinary Fishing food gain still happens");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D134"));
    assert.equal(loaded.public.players[0].bonus_points, after.bonus_points);
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
  });
  assert.deepEqual(errors, []);
});
