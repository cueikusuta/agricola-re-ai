"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, saveReload, setupOccupation, start, nextRound,
} = require("./support/verify-batch16.cjs");

const noReedPick = v => {
  const space = ["day_laborer", "fishing", "grain_seeds", "clay_pit", "forest", "copse", "grove", "hollow"]
    .find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
};

test("C078: Reed-Hatted Toad places 1 reed on rounds current+5/7/9/11/13 and pays it at round start", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C078", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C078", "E2E_SETUP_C078"],
    definitions: {E2E_SETUP_C078: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C078");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, noReedPick, 400);
  const foodBefore = view.public.players[0].supply.food;
  view = await playMinor(ctx, "C078");
  assert.ok(view.public.players[0].played_cards.includes("C078"));
  assert.equal(view.public.players[0].supply.food, foodBefore - 1, "C078 costs 1 food");

  const base = view.public.round;
  const schedule = view.public.players[0].round_space_deliveries ?? {};
  const marked = [];
  for (const offset of [5, 7, 9, 11, 13]) {
    const target = base + offset;
    if (target > 14) continue;
    marked.push(target);
    const entries = schedule[target] ?? [];
    assert.ok(entries.some(d => d.card_id === "C078" && JSON.stringify(d.payload).includes("reed")),
      `C078 places reed on round ${target}`);
  }
  assert.ok(marked.length >= 4, "C078 marks four or more rounds when played in round 1");

  let collected = 0;
  while (view.public.round < marked[marked.length - 1]) {
    const reedBefore = view.public.players[0].supply.reed;
    view = await nextRound(api, view, noReedPick);
    const expected = marked.includes(view.public.round) ? 1 : 0;
    assert.equal(view.public.players[0].supply.reed, reedBefore + expected,
      `round ${view.public.round} start pays the C078 reed only on marked rounds`);
    collected += expected;
  }
  assert.equal(collected, marked.length, "every marked round paid its reed");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C078"));
  });
  assert.deepEqual(errors, []);
});
