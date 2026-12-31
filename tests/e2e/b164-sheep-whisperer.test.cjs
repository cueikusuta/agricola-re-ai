"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, quiet, saveReload, setupOccupation, start,
} = require("./support/verify-batch13.cjs");
const {animalCount} = require("./support/verify-batch7.cjs");

test("B164: Sheep Whisperer places sheep on round spaces current+2/+5/+8/+10", {
  timeout: 420000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B164", {food: 20});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B164", "E2E_SETUP_B164"],
    definitions: {E2E_SETUP_B164: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B164");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet);
  const round = view.public.round;
  view = await playOccupation(ctx, "B164");
  assert.ok(view.public.players[0].played_cards.includes("B164"));

  const deliveries = view.public.players[0].round_space_deliveries;
  assert.ok(deliveries, "the view reports round space deliveries");
  const expectedRounds = [2, 5, 8, 10].map(offset => round + offset).filter(target => target <= 14);
  for (const target of expectedRounds) {
    const entries = deliveries[String(target)] || [];
    assert.ok(entries.some(entry => entry.card_id === "B164" &&
      entry.payload?.animal?.animal === "sheep" && entry.payload?.animal?.amount === 1),
      `round ${target} should receive 1 sheep from B164`);
  }

  const firstRound = expectedRounds[0];
  view = await driveUntil(api, view,
    v => v.public.round === firstRound && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && !v.harvest, quiet, 900);
  assert.ok(animalCount(view.public.players[0], "sheep") >= 1,
    `the scheduled sheep arrives at round ${firstRound}`);
  if (view.harvest) view = await finishHarvest(api, view);

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B164"));
  });
  assert.deepEqual(errors, []);
});
