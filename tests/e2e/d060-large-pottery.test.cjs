"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch21.cjs");

// D060 大製陶所 (Large Pottery): cost 1 clay + 1 stone and returning Pottery;
// anytime 1 clay -> 2 food; bottles 3/5/6/7 clay at scoring for 1/2/3/4 VP.
test("D060: returning Pottery pays the play cost and exposes the anytime 1 clay -> 2 food conversion", {
  timeout: 300000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D060", {food: 25});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["D060", "E2E_SETUP_D060"],
    definitions: {E2E_SETUP_D060: setup},
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D060"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D060");
  view = await driveUntil(api, view,
    v => v.legal.includes("major_improvement") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && !v.harvest &&
      (v.public.improvement_market || []).includes("pottery"),
    idle, 800);
  view = await api("/api/play", {
    space: "major_improvement",
    detail: {Buy: {improvement: "pottery", instant_bake: 0}},
  });
  assert.ok(view.public.players[0].improvements.includes("pottery"));
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("D060") && !v.decision && !v.harvest,
    idle, 800);
  const before = view.public.players[0];
  view = await playMinor(ctx, "D060");
  const after = view.public.players[0];
  assert.ok(after.played_cards.includes("D060"));
  assert.equal(after.improvements.includes("pottery"), false,
    "the printed prerequisite returns the owned Pottery improvement");
  assert.equal(after.supply.stone, before.supply.stone - 1, "1 stone is paid");

  await page.reload();
  await page.waitForFunction(() => !!state && !busy);
  const hints = await page.evaluate(() => state.free_action_hints);
  const index = (hints?.exchanges ?? []).findIndex(item => item.CardAnytime?.card_id === "D060");
  assert.ok(index >= 0, "the browser lists D060's anytime clay -> 2 food exchange");
  await page.locator("#free").click();
  await page.locator("#freeKind").selectOption(`exchange:${index}`);
  const clayBefore = after.supply.clay;
  const foodBefore = after.supply.food;
  const accepted = await ctx.uiPost("/api/free", () => page.locator("#confirm").click());
  assert.equal(accepted.ok, true, accepted.text);
  const next = accepted.view.public.players[0];
  assert.equal(next.supply.clay, clayBefore - 1, "1 clay is paid");
  assert.equal(next.supply.food, foodBefore + 2, "2 food is gained");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D060"));
    assert.equal(loaded.public.players[0].supply.food, next.supply.food);
  });
  assert.deepEqual(errors, []);
});
