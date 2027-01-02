"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, growSecondWorker, idle, playMinor, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch23.cjs");

// E057 チーズフォンデュ (Cheese Fondue): minor improvement, cost 1 clay, 1
// printed point. Each time at least 1 grain is baked into bread, gain 1 extra
// food for each of sheep and cattle kept.
test("E057: baking bread with a sheep and a cattle adds 2 food", {
  timeout: 300000,
}, async t => {
  const setup = richOccupation("E2E_SETUP_E057", [
    {OnPlayGainAnimal: {animal: "sheep", amount: 1}},
    {OnPlayGainAnimal: {animal: "cattle", amount: 1}},
  ]);
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E057", "E2E_SETUP_E057"],
    definitions: {E2E_SETUP_E057: setup},
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E057"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E057");
  view = await growSecondWorker(ctx, view);
  view = await driveUntil(api, view,
    v => v.legal.includes("major_improvement") && v.public.active_player === 0 &&
      !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0],
    idle, 600);
  await page.reload();
  await page.waitForFunction(() => !!state && !busy);
  await ctx.openSpace("major_improvement");
  await page.locator("#buyKind").selectOption("major");
  await page.locator("#buy").selectOption("fireplace2");
  const bought = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(bought.ok, true, bought.text);
  assert.ok(bought.view.public.players[0].improvements.includes("fireplace2"));

  view = await driveUntil(api, bought.view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E057"),
    idle, 600);
  const before = view.public.players[0];
  view = await playMinor(ctx, "E057");
  assert.ok(view.public.players[0].played_cards.includes("E057"));
  assert.equal(view.public.players[0].supply.clay, before.supply.clay - 1, "pays 1 clay");
  assert.equal(view.standings.scores[0].categories.cards, 1, "printed 1 point");

  view = await driveUntil(api, view,
    v => v.legal.includes("grain_utilization") && v.public.active_player === 0 &&
      !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0],
    idle, 600);
  const foodBefore = view.public.players[0].supply.food;
  const grainBefore = view.public.players[0].supply.grain;
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {SowDetailed: {plantings: [], baking: [{improvement: "fireplace2", grain: 1}]}},
  });
  const after = view.public.players[0];
  console.log("E057 delta", JSON.stringify({
    foodDelta: after.supply.food - foodBefore,
    grainDelta: after.supply.grain - grainBefore,
  }));
  assert.equal(after.supply.grain, grainBefore - 1, "1 grain is baked");
  assert.equal(after.supply.food, foodBefore + 1 + 2,
    "the baked bread plus 1 sheep and 1 cattle bonus");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E057"));
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
  });
  assert.deepEqual(errors, []);
});
