"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, saveReload, setupOccupation, start, quietPick,
} = require("./support/verify-batch17.cjs");

test("C122: Bricklayer reduces the clay cost of renovation by 1", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C122",
    {food: 20, wood: 10, clay: 10, reed: 10, stone: 10, grain: 5, vegetable: 3});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C122", "E2E_SETUP_C122"],
    definitions: {E2E_SETUP_C122: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C122");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C122"),
    quietPick, 400);
  view = await playOccupation(ctx, "C122");
  assert.ok(view.public.players[0].played_cards.includes("C122"));

  view = await driveUntil(api, view,
    v => v.legal.includes("house_redevelopment") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest,
    quietPick, 400);
  const before = view.public.players[0].supply;
  view = await api("/api/play", {
    space: "house_redevelopment",
    detail: {RenovateDetailed: {
      bonus_improvement: null, instant_baking: [], purchase_mode: "Auto", pastures: [], occupancy: null,
    }},
  });
  assert.equal(view.public.players[0].house, "clay", "the house was renovated to clay");
  assert.equal(before.clay - view.public.players[0].supply.clay, 1,
    "C122 reduces the 2-room renovation's 2 clay to 1");
  assert.equal(before.reed - view.public.players[0].supply.reed, 1, "the reed cost is unchanged");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C122"));
    assert.equal(loaded.public.players[0].house, "clay");
  });
  assert.deepEqual(errors, []);
});
