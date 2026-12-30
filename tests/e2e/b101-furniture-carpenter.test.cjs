"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, safe, setupOccupation, start,
} = require("./support/verify-batch11.cjs");

// Known Web gap: B101's field-phase optional exchange (pay 2 food for 1
// bonus point at each harvest while any player has Joinery) is queued as a
// HarvestDecisionWindow(BonusPointExchange) but the Web has no renderer for it.
// At the round-4 harvest the browser jumps straight to feeding with
// `decision: null`, so the purchase is never offered.
test("B101: Furniture Carpenter offers the harvest 2-food-for-1-point purchase in the browser", {
  timeout: 240000,
  todo: "the field-phase BonusPointExchange offer never appears (decision null at harvest feeding)",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B101", {food: 20, wood: 4, stone: 2});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B101", "E2E_SETUP_B101"],
    definitions: {E2E_SETUP_B101: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B101");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  view = await playOccupation(ctx, "B101");
  assert.ok(view.public.players[0].played_cards.includes("B101"));

  view = await driveUntil(api, view,
    v => v.legal.includes("major_improvement") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  view = await api("/api/play", {
    space: "major_improvement",
    detail: {Buy: {improvement: "joinery", instant_bake: 0}},
  });
  assert.ok(view.public.players[0].improvements.includes("joinery"));

  for (let step = 0; step < 60 && !view.harvest && !view.decision; step++) {
    const action = safe(view);
    assert.ok(action, `no safe action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  await page.reload();
  await page.waitForFunction(() => state !== null && !busy);
  const offered = view.decision !== null ||
    (await page.locator("#actions button").filter({hasText: /ボーナス.*点|食料2/}).count()) > 0 ||
    (await page.locator("#harvestSpend_B101").count()) > 0;
  assert.equal(offered, true,
    "the browser must offer B101's 2 food for 1 point exchange at the harvest");
  assert.deepEqual(errors, []);
});
