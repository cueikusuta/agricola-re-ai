"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

const quietPick = safe;

async function nextRound(api, view, choose) {
  const round = view.public.round;
  let current = view;
  for (let step = 0; step < 120 && current.public.round === round; step++) {
    assert.equal(current.decision, null, "no decision interrupts the quiet round");
    if (current.harvest) { current = await finishHarvest(api, current); continue; }
    const action = choose(current);
    assert.ok(action, `no quiet action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(current.public.round > round, "the game advanced to the next round");
  return current;
}

test("C047: Garden Claw places food on remaining round spaces up to 3x the planted fields", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C047", {food: 20, wood: 5, grain: 3});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C047", "E2E_SETUP_C047"],
    definitions: {E2E_SETUP_C047: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C047");

  view = await driveUntil(api, view,
    v => v.legal.includes("farmland") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  const cell = view.detail_hints.farmland.plow_cells[0];
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});

  view = await driveUntil(api, view,
    v => v.legal.includes("grain_utilization") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {SowDetailed: {plantings: [{cell, crop: "grain", extra: false}], baking: []}},
  });
  const planted = view.public.players[0].farm.filter(c =>
    c.tile && typeof c.tile === "object" && c.tile.Field &&
    c.tile.Field.crop === "grain" && c.tile.Field.remaining > 0).length;
  assert.equal(planted, 1, "one planted grain field");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  const round = view.public.round;
  view = await playMinor(ctx, "C047");
  assert.ok(view.public.players[0].played_cards.includes("C047"));

  const placed = Math.min(3 * planted, 14 - round);
  const schedule = view.public.players[0].round_space_deliveries ?? {};
  for (let k = 1; k <= placed; k++) {
    assert.ok((schedule[round + k] ?? []).some(d => d.card_id === "C047"),
      `C047 places food on round ${round + k}`);
  }
  assert.ok(!(schedule[round + placed + 1] ?? []).some(d => d.card_id === "C047"),
    "no food is placed beyond 3x the planted fields");

  let collected = 0;
  for (let i = 0; i < placed; i++) {
    const roundBefore = view.public.round;
    const foodBefore = view.public.players[0].supply.food;
    view = await nextRound(api, view, quietPick);
    const remaining = view.public.players[0].round_space_deliveries ?? {};
    assert.ok(!(remaining[view.public.round] ?? []).some(d => d.card_id === "C047"),
      `the C047 marker on round ${view.public.round} is consumed at round start`);
    if (![4, 7, 9, 11, 13, 14].includes(roundBefore)) {
      assert.equal(view.public.players[0].supply.food, foodBefore + 1,
        `C047 places food on round ${view.public.round}`);
      collected++;
    }
  }
  assert.ok(collected >= 1, "at least one non-harvest round start collects the C047 food");
  const roundBeforeExtra = view.public.round;
  const after = view.public.players[0].supply.food;
  view = await nextRound(api, view, quietPick);
  if (![4, 7, 9, 11, 13, 14].includes(roundBeforeExtra)) {
    assert.equal(view.public.players[0].supply.food, after,
      "no food is placed beyond 3x the planted fields");
  }
  assert.ok(view.public.round > roundBeforeExtra);

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C047"));
  });
  assert.deepEqual(errors, []);
});
