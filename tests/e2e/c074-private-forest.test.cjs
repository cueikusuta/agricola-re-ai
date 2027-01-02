"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, saveReload, setupOccupation, start, nextRound,
} = require("./support/verify-batch16.cjs");

const noWoodPick = v => {
  const space = ["day_laborer", "fishing", "grain_seeds", "clay_pit", "reed_bank", "hollow"]
    .find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
};

test("C074: Private Forest places 1 wood on every remaining even round space and pays it at round start", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C074", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C074", "E2E_SETUP_C074"],
    definitions: {E2E_SETUP_C074: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C074");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, noWoodPick, 400);
  const foodBefore = view.public.players[0].supply.food;
  view = await playMinor(ctx, "C074");
  assert.ok(view.public.players[0].played_cards.includes("C074"));
  assert.equal(view.public.players[0].supply.food, foodBefore - 2, "C074 costs 2 food");

  const base = view.public.round;
  const schedule = view.public.players[0].round_space_deliveries ?? {};
  for (let round = base + 1; round <= 14; round++) {
    const entries = schedule[round] ?? [];
    if (round % 2 === 0) {
      assert.ok(entries.some(d => d.card_id === "C074" && JSON.stringify(d.payload).includes("wood")),
        `C074 places 1 wood on remaining even round ${round}`);
    } else {
      assert.ok(!entries.some(d => d.card_id === "C074"),
        `C074 places nothing on odd round ${round}`);
    }
  }

  let collected = 0;
  for (let step = 0; step < 6; step++) {
    const roundBefore = view.public.round;
    const woodBefore = view.public.players[0].supply.wood;
    view = await nextRound(api, view, noWoodPick);
    const roundAfter = view.public.round;
    assert.equal(view.public.players[0].supply.wood, woodBefore + (roundAfter % 2 === 0 ? 1 : 0),
      `round ${roundAfter} start pays the C074 wood only on even rounds`);
    if (roundAfter % 2 === 0) collected++;
    if (roundBefore >= 14) break;
  }
  assert.ok(collected >= 2, "C074 paid wood at even round starts");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C074"));
  });
  assert.deepEqual(errors, []);
});
