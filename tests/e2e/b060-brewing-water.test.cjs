"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playMinor, playOccupation, readGame, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch11.cjs");

test("B060: paying 1 grain on Fishing schedules 1 food on each of the next 6 round spaces", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B060", {grain: 4, food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B060", "E2E_SETUP_B060"],
    definitions: {E2E_SETUP_B060: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B060");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 && !v.decision, safe);
  view = await playMinor(ctx, "B060");
  assert.ok(view.public.players[0].played_cards.includes("B060"));

  view = await driveUntil(api, view,
    v => v.legal.includes("fishing") && v.public.workers_placed[0] === 0 && !v.decision, safe);
  const useRound = view.public.round;
  const grainBefore = view.public.players[0].supply.grain;
  view = await api("/api/play", {space: "fishing", detail: "None"});
  assert.equal(view.decision?.type, "after_worker_optional", "Fishing opens the B060 choice");
  assert.equal(view.decision.source_card, "B060");
  assert.equal(view.decision.action, "pay_to_schedule_food");
  assert.equal(view.public.players[0].supply.grain, grainBefore, "grain is not taken before answering");

  await page.reload();
  await page.waitForFunction(() => state?.decision?.type === "after_worker_optional" && !busy);
  assert.match(await page.locator("#notice").textContent(), /B060.*次の6ラウンド/);
  assert.equal(await page.locator("#afterWorkerOptionalAccept").isVisible(), true);
  const [response] = await Promise.all([
    page.waitForResponse(r => new URL(r.url()).pathname === "/api/decision" && r.request().method() === "POST"),
    page.locator("#afterWorkerOptionalAccept").click(),
  ]);
  assert.equal(response.ok(), true, await response.text());
  view = await response.json();
  assert.equal(view.decision, null);
  assert.equal(view.public.players[0].supply.grain, grainBefore - 1, "1 grain was paid");

  const game = await readGame(ctx);
  const scheduled = game.delayed_well || {};
  const targets = [];
  for (const [round, seats] of Object.entries(scheduled)) {
    assert.ok(Array.isArray(seats), `round ${round} payload is an array`);
    if (seats.includes(0)) targets.push(Number(round));
  }
  assert.deepEqual(targets.sort((a, b) => a - b),
    [useRound + 1, useRound + 2, useRound + 3, useRound + 4, useRound + 5, useRound + 6],
    "one food is scheduled on each of the next 6 round spaces");

  let collected = 0;
  let lastRound = view.public.round;
  let lastFood = view.public.players[0].supply.food;
  for (let step = 0; step < 300 && collected < 3; step++) {
    if (view.public.finished) break;
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    if (view.harvest) {
      const before = view.public.players[0].supply.food;
      const family = view.public.players[0].family;
      view = await finishHarvest(api, view);
      const after = view.public.players[0].supply.food;
      assert.equal(after, before + 1 - family * 2, "the next round's scheduled food is collected before feeding");
      collected += 1;
      lastRound = view.public.round;
      lastFood = after;
      continue;
    }
    if (view.public.round !== lastRound) {
      assert.equal(view.public.players[0].supply.food, lastFood + 1,
        `round ${view.public.round} collects its scheduled food`);
      collected += 1;
      lastRound = view.public.round;
      lastFood = view.public.players[0].supply.food;
      continue;
    }
    const action = safe(view);
    assert.ok(action, `no legal idle action at round ${view.public.round}`);
    const before = view.public.players[0].supply.food;
    view = await api("/api/play", {space: action[0], detail: action[1]});
    if (view.public.round === lastRound) {
      assert.equal(view.public.players[0].supply.food, before, `${action[0]} adds no food`);
    }
  }
  assert.ok(collected >= 3, "scheduled food is collected at subsequent round starts");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B060"));
  });
  assert.deepEqual(errors, []);
});
