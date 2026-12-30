"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch11.cjs");

test("B069: Potters Market pays 2 wood, then anytime pays 3 clay and 2 food to place vegetables on 2 round spaces", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B069", {wood: 4, clay: 4, food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B069", "E2E_SETUP_B069"],
    definitions: {E2E_SETUP_B069: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B069");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 && !v.decision, safe);
  const beforePlay = view.public.players[0].supply;
  view = await playMinor(ctx, "B069");
  assert.ok(view.public.players[0].played_cards.includes("B069"));
  assert.equal(view.public.players[0].supply.wood, beforePlay.wood - 2, "2 wood cost");

  assert.ok(Array.isArray(view.free_action_hints?.future_round_placements) &&
    view.free_action_hints.future_round_placements.length > 0,
  "the Web exposes the B069 anytime placement");
  const offer = view.free_action_hints.future_round_placements.find(action =>
    action.CardAnytime?.card_id === "B069");
  assert.ok(offer, "the anytime offer belongs to B069");

  const round = view.public.round;
  await page.reload();
  await page.waitForFunction(() => state !== null && !busy);
  await page.locator("#free").click();
  const option = page.locator('#freeKind option[value^="future-round:"]');
  const index = (await option.evaluateAll(options =>
    options.findIndex(o => o.textContent.includes("B069"))));
  assert.ok(index >= 0, "the B069 offer is listed in the browser free-action picker");
  assert.match(await option.nth(index).textContent(), /ラウンド\d+・\d+.*野菜/);
  await page.locator("#freeKind").selectOption(`future-round:${index}`);
  const clayBefore = view.public.players[0].supply.clay;
  const foodBefore = view.public.players[0].supply.food;
  const [response] = await Promise.all([
    page.waitForResponse(r => new URL(r.url()).pathname === "/api/free" && r.request().method() === "POST"),
    page.locator("#confirm").click(),
  ]);
  assert.equal(response.ok(), true, await response.text());
  view = await response.json();
  assert.equal(view.public.players[0].supply.clay, clayBefore - 3, "3 clay paid");
  assert.equal(view.public.players[0].supply.food, foodBefore - 2, "2 food paid");

  const collected = [];
  let lastRound = view.public.round;
  let lastVeg = view.public.players[0].supply.vegetable;
  for (let step = 0; step < 240 && collected.length < 2; step++) {
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    if (view.public.finished) break;
    if (view.harvest) {
      view = await finishHarvest(api, view);
      if (view.public.round !== lastRound) {
        const veg = view.public.players[0].supply.vegetable;
        assert.equal(veg, lastVeg + 1, `round ${view.public.round} start collects 1 vegetable`);
        collected.push(view.public.round);
        lastRound = view.public.round;
        lastVeg = veg;
      }
      continue;
    }
    if (view.public.round !== lastRound) {
      const veg = view.public.players[0].supply.vegetable;
      assert.equal(veg, lastVeg + 1, `round ${view.public.round} start collects 1 vegetable`);
      collected.push(view.public.round);
      lastRound = view.public.round;
      lastVeg = veg;
      continue;
    }
    const action = safe(view);
    assert.ok(action, `no legal idle action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.deepEqual(collected, [round + 1, round + 2],
    "the 2 vegetable markers are collected at the next 2 round starts");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B069"));
  });
  assert.deepEqual(errors, []);
});
