"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playMinor, playOccupation, safe, saveReload, start, setupOccupation,
} = require("./support/verify-batch12.cjs");

const quietPick = safe;

test("C046: Mandoline pays 1 vegetable for 1 bonus point and places 1 food on each of the next 2 round spaces", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C046", {food: 20, wood: 3, vegetable: 4});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C046", "E2E_SETUP_C046"],
    definitions: {E2E_SETUP_C046: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C046");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await playMinor(ctx, "C046");
  assert.ok(view.public.players[0].played_cards.includes("C046"));

  view = await driveUntil(api, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      Array.isArray(v.free_action_hints?.future_round_placements) &&
      v.free_action_hints.future_round_placements.some(a => a.CardAnytime?.card_id === "C046"),
    quietPick, 200);
  assert.ok(Array.isArray(view.free_action_hints?.future_round_placements) &&
    view.free_action_hints.future_round_placements.some(a => a.CardAnytime?.card_id === "C046"),
  "the Web exposes the C046 anytime placement");
  const round = view.public.round;
  await page.reload();
  await page.waitForFunction(() => state !== null && !busy);
  await page.locator("#free").click();
  const option = page.locator('#freeKind option[value^="future-round:"]');
  const index = await option.evaluateAll(options =>
    options.findIndex(o => o.textContent.includes("C046")));
  assert.ok(index >= 0, "the C046 offer is listed in the browser free-action picker");
  await page.locator("#freeKind").selectOption(`future-round:${index}`);
  const vegetableBefore = view.public.players[0].supply.vegetable;
  const pointsBefore = view.public.players[0].bonus_points ?? 0;
  const [response] = await Promise.all([
    page.waitForResponse(r => new URL(r.url()).pathname === "/api/free" && r.request().method() === "POST"),
    page.locator("#confirm").click(),
  ]);
  assert.equal(response.ok(), true, await response.text());
  view = await response.json();
  assert.equal(view.public.players[0].supply.vegetable, vegetableBefore - 1, "1 vegetable paid");
  assert.equal((view.public.players[0].bonus_points ?? 0), pointsBefore + 1,
    "C046 grants 1 bonus point immediately");

  const collected = [];
  let lastRound = view.public.round;
  let lastFood = view.public.players[0].supply.food;
  for (let step = 0; step < 240 && collected.length < 2; step++) {
    assert.equal(view.decision, null, "no unexpected decision while collecting C046 food");
    if (view.public.finished) break;
    if (view.harvest) {
      view = await finishHarvest(api, view);
      if (view.public.round !== lastRound) {
        const food = view.public.players[0].supply.food;
        assert.equal(food, lastFood + 1, `round ${view.public.round} start collects 1 food`);
        collected.push(view.public.round);
        lastRound = view.public.round;
        lastFood = food;
      }
      continue;
    }
    if (view.public.round !== lastRound) {
      const food = view.public.players[0].supply.food;
      assert.equal(food, lastFood + 1, `round ${view.public.round} start collects 1 food`);
      collected.push(view.public.round);
      lastRound = view.public.round;
      lastFood = food;
      continue;
    }
    const action = quietPick(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.deepEqual(collected, [round + 1, round + 2],
    "the 2 food markers are collected at the next 2 round starts");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C046"));
  });
  assert.deepEqual(errors, []);
});
