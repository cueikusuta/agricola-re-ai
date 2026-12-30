"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, start,
} = require("./support/verify-batch17.cjs");
const {richSetup} = require("./support/verify-batch19.cjs");

test("D017: Drill Harrow offers an optional pay-3-food plow before an unconditional Sow", {
  timeout: 300000,
  todo: "種まき前の D017 任意選択（食料3で畑1を耕す）が提示されず、3食料を自動で支払って耕してしまう",
}, async t => {
  const setup = richSetup("E2E_SETUP_D017");
  const ctx = await start(t, {players: 2, cardIds: ["D017", "E2E_SETUP_D017"], definitions: {E2E_SETUP_D017: setup}});
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("E2E_SETUP_D017") && !v.decision,
    idle, 300);
  view = await playOccupation(ctx, "E2E_SETUP_D017");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("D017") && !v.decision,
    idle, 300);
  view = await playMinor(ctx, "D017");
  view = await driveUntil(api, view,
    v => v.legal.includes("farmland") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision,
    idle, 400);
  const cell = view.detail_hints.farmland.plow_cells[0];
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  view = await driveUntil(api, view,
    v => v.legal.includes("grain_utilization") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision,
    idle, 400);
  const before = view.public.players[0].supply.food;
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {SowDetailed: {plantings: [{cell, crop: "grain"}], baking: []}},
  });
  assert.equal(view.public.players[0].supply.food, before,
    "the optional 3-food payment must be offered before any food is taken");
  assert.equal(view.decision?.source_card, "D017", "the optional before-sow plow offer is presented");
  assert.deepEqual(errors, []);
});
