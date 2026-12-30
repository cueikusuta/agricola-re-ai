"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, setupOccupation, start, quietPick,
} = require("./support/verify-batch16.cjs");

test("C069: Land Consolidation exposes the anytime 3 grain to 1 vegetable exchange in the Web free actions", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C069", {food: 20, wood: 10, grain: 5});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C069", "E2E_SETUP_C069"],
    definitions: {E2E_SETUP_C069: setup},
  });
  const {api, errors} = ctx;
  const exchange = item => item.CardAnytime?.card_id === "C069";
  const hasExchange = view => (view.free_action_hints?.exchanges ?? []).some(exchange);

  let view = await playOccupation(ctx, "E2E_SETUP_C069");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C069"),
    quietPick, 400);
  view = await playMinor(ctx, "C069");
  assert.ok(view.public.players[0].played_cards.includes("C069"));

  view = await driveUntil(api, view,
    v => v.legal.includes("farmland") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  const field = view.detail_hints.farmland.plow_cells[0];
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell: field}}});
  view = await driveUntil(api, view,
    v => v.legal.includes("grain_utilization") && v.public.active_player === 0 &&
      !v.decision && !v.harvest, quietPick, 400);
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {SowDetailed: {plantings: [{cell: field, crop: "grain", extra: false}], baking: []}},
  });
  assert.equal(view.public.players[0].farm[field].tile.Field.remaining, 3,
    "one grain sowing stacks exactly 3 grain on the field");

  view = await driveUntil(api, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest && hasExchange(v),
    quietPick, 400);
  const action = view.free_action_hints.exchanges.find(exchange);
  const grainBefore = view.public.players[0].supply.grain;
  const resolved = await api("/api/free", {action});
  const tile = resolved.public.players[0].farm[field].tile.Field;
  assert.equal(tile.crop, "vegetable", "the field's 3 grain became 1 vegetable");
  assert.equal(tile.remaining, 1, "the vegetable stack sits in the same field");
  assert.equal(resolved.public.players[0].supply.grain, grainBefore,
    "the exchange uses the field grain, not the supply");
  assert.deepEqual(errors, []);
});
