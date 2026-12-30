"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation} = require("./support/verify.cjs");

test("A044: Pond Hut requires exactly 2 occupations and puts food on 3 rounds", {
  timeout: 150000,
}, async t => {
  const setup1 = setupOccupation("E2E_SETUP_A044_1", {wood: 2});
  const setup2 = setupOccupation("E2E_SETUP_A044_2", {});
  const ctx = await prepare(t, ["A044", setup1, setup2],
    ["A044", "E2E_SETUP_A044_1", "E2E_SETUP_A044_2"], 2);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_A044_1");
  view = await advanceUntil(api, view, v => v.legal.includes("lessons") && !v.decision, 200);
  view = await playOccupation(api, page, ctx, "E2E_SETUP_A044_2");
  const placed = v => (v.public.workers_placed ?? []).reduce((a, b) => a + b, 0);
  const quota = v => (v.public.work_quota ?? []).reduce((a, b) => a + b, 0);
  view = await advanceUntil(api, view,
    v => v.legal.includes("meeting_place") && !v.decision && placed(v) + 1 < quota(v), 220);
  await reload();
  const before = view.public.players[0];
  const round = view.public.round;
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("A044");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.equal(played.view.public.players[0].supply.wood, before.supply.wood - 1, "1 wood cost");
  assert.ok(played.view.public.players[0].played_cards.includes("A044"));
  const deliveries = played.view.public.players[0].round_space_deliveries ?? {};
  const afterRound = played.view.public.round;
  for (const offset of [1, 2, 3]) {
    const target = round + offset;
    const mine = (deliveries[target] ?? []).filter(entry => entry.card_id === "A044");
    if (target <= afterRound) continue;
    assert.equal(mine.length, 1, `round ${target} should receive the A044 food`);
    assert.deepEqual(mine[0].payload, {good: {good: "food", amount: 1}});
  }
  if (afterRound > round) {
    assert.equal(played.view.public.players[0].supply.food, before.supply.food + 1,
      "the round+1 delivery is collected at round start");
  }
  assert.deepEqual(errors, []);
});
