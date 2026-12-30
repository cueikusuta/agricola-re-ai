"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishTurnsUntilHarvest, playMinor, playOccupation, setupOccupation, start,
} = require("./support/verify-batch14.cjs");

const SAFE = ["fishing", "day_laborer", "reed_bank", "clay_pit", "hollow", "copse", "grove",
  "forest", "traveling_players"];

function safePick(view) {
  const space = SAFE.find(id => view.legal.includes(id));
  if (space) return [space, "None"];
  if (view.legal.includes("resource_market")) return ["resource_market", "None"];
  return null;
}

test("C029: Beer Table offers to pay 1 grain for 2 points at the end of the field phase", {
  timeout: 360000,
  todo: "C029's HarvestDecisionWindow is not projected by the Web; the harvest view stops with an unsupported decision",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C029", {food: 20, wood: 6});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C029", "E2E_SETUP_C029"],
    definitions: {E2E_SETUP_C029: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C029");
  view = await driveUntil(api, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("meeting_place") && v.public.players[0].supply.grain === 0,
    safePick, 600);
  view = await playMinor(ctx, "C029");
  assert.ok(view.public.players[0].played_cards.includes("C029"), "C029 requires no grain at play time");

  view = await driveUntil(api, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("grain_seeds"), safePick, 600);
  view = await api("/api/play", {space: "grain_seeds", detail: "None"});
  assert.ok(view.public.players[0].supply.grain >= 1, "grain is in stock before the harvest");

  view = await finishTurnsUntilHarvest(ctx, view);
  assert.equal(view.decision?.source_card, "C029",
    "the Web offers the Beer Table's 1 grain for 2 points exchange");
  assert.deepEqual(errors, []);
});
