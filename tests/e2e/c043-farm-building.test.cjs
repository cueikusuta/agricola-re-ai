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

test("C043: Farm Building places 1 food on the next 3 round spaces after building a major improvement", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C043",
    {food: 20, wood: 12, clay: 12, stone: 12, reed: 6});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C043", "E2E_SETUP_C043"],
    definitions: {E2E_SETUP_C043: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C043");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await playMinor(ctx, "C043");
  assert.ok(view.public.players[0].played_cards.includes("C043"));

  view = await driveUntil(api, view,
    v => v.legal.includes("major_improvement") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await api("/api/play", {
    space: "major_improvement",
    detail: {BuyWithMode: {improvement: "fireplace2", instant_baking: [], mode: "Auto"}},
  });
  assert.ok(view.public.players[0].improvements.includes("fireplace2"));
  const base = view.public.round;
  const schedule = view.public.players[0].round_space_deliveries ?? {};
  for (let k = 1; k <= 3; k++) {
    assert.ok((schedule[base + k] ?? []).some(d => d.card_id === "C043" &&
      JSON.stringify(d.payload).includes("food")),
    `C043 places 1 food on round ${base + k}`);
  }

  let collected = 0;
  for (let i = 0; i < 3; i++) {
    const roundBefore = view.public.round;
    const foodBefore = view.public.players[0].supply.food;
    view = await nextRound(api, view, quietPick);
    const remaining = view.public.players[0].round_space_deliveries ?? {};
    assert.ok(!(remaining[view.public.round] ?? []).some(d => d.card_id === "C043"),
      `the C043 marker on round ${view.public.round} is consumed at round start`);
    if (![4, 7, 9, 11, 13, 14].includes(roundBefore)) {
      assert.equal(view.public.players[0].supply.food, foodBefore + 1,
        `C043 places 1 food on round ${view.public.round} and it is collected at round start`);
      collected++;
    }
  }
  assert.ok(collected >= 1, "at least one non-harvest round start collects the C043 food");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C043"));
  });
  assert.deepEqual(errors, []);
});
