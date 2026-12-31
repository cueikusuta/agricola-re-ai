"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, pickFrom, playOccupation, setupOccupation, start,
} = require("./support/verify-batch17.cjs");

const avoidDayLaborer = pickFrom([
  "fishing", "reed_bank", "clay_pit", "grain_seeds", "forest", "copse",
  "grove", "hollow", "resource_market",
]);

// C126 opens its optional "pay 1 food for 1 stone" exchange as an
// after-worker pending decision that the Web presents and can resolve.
test("C126: Excavator adds 1 wood and 1 clay after Day Laborer and offers 1 stone for 1 food", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C126", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C126", "E2E_SETUP_C126"],
    definitions: {E2E_SETUP_C126: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C126");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C126"),
    avoidDayLaborer, 600);
  view = await playOccupation(ctx, "C126");
  assert.ok(view.public.players[0].played_cards.includes("C126"));
  view = await driveUntil(api, view,
    v => v.legal.includes("day_laborer") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest,
    avoidDayLaborer, 600);
  const before = view.public.players[0].supply;
  view = await api("/api/play", {space: "day_laborer", detail: "None"});
  assert.equal(view.decision?.source_card, "C126", "the optional 1 food for 1 stone offer is presented");
  assert.equal(view.public.players[0].supply.wood - before.wood, 1, "1 wood is gained");
  assert.equal(view.public.players[0].supply.clay - before.clay, 1, "1 clay is gained");
  assert.deepEqual(errors, []);
});
