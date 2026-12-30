"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, saveReload, setupOccupation, start, nextRound,
} = require("./support/verify-batch16.cjs");

const noClayPick = v => {
  const space = ["day_laborer", "fishing", "grain_seeds", "reed_bank", "forest", "copse", "grove", "hollow"]
    .find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
};

test("C077: Clay Supply places 1 clay on the next 3 round spaces and pays it at round start", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C077", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C077", "E2E_SETUP_C077"],
    definitions: {E2E_SETUP_C077: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C077");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, noClayPick, 400);
  const foodBefore = view.public.players[0].supply.food;
  view = await playMinor(ctx, "C077");
  assert.ok(view.public.players[0].played_cards.includes("C077"));
  assert.equal(view.public.players[0].supply.food, foodBefore - 1, "C077 costs 1 food");

  const base = view.public.round;
  const schedule = view.public.players[0].round_space_deliveries ?? {};
  for (let k = 1; k <= 3; k++) {
    const entries = schedule[base + k] ?? [];
    assert.ok(entries.some(d => d.card_id === "C077" && JSON.stringify(d.payload).includes("clay")),
      `C077 places clay on round ${base + k}`);
  }
  assert.ok(!(schedule[base + 4] ?? []).some(d => d.card_id === "C077"),
    "C077 places nothing on the fourth round");

  let collected = 0;
  for (let k = 0; k < 3; k++) {
    const clayBefore = view.public.players[0].supply.clay;
    view = await nextRound(api, view, noClayPick);
    assert.equal(view.public.players[0].supply.clay, clayBefore + 1,
      `round ${view.public.round} start pays the C077 clay`);
    collected++;
  }
  assert.equal(collected, 3);

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C077"));
  });
  assert.deepEqual(errors, []);
});
