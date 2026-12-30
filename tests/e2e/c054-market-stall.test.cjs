"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

test("C054: Market Stall is paid with a supply stable and offers 1 grain plus 1 fence for 5 food after the field phase", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C054", {food: 20, grain: 3});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C054", "E2E_SETUP_C054"],
    definitions: {E2E_SETUP_C054: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C054");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe, 400);
  const stablesBefore = view.public.players[0].stables_removed_from_stock ?? 0;
  view = await playMinor(ctx, "C054");
  assert.ok(view.public.players[0].played_cards.includes("C054"));
  assert.equal(view.public.players[0].stables_removed_from_stock ?? 0, stablesBefore + 1,
    "C054 returns 1 stable from the supply");

  let reached = false;
  for (let step = 0; step < 400 && !reached; step++) {
    if (view.public.finished) break;
    if (view.harvest) {
      reached = true;
      break;
    }
    assert.equal(view.decision, null, "no unexpected decision before the harvest field phase");
    const action = safe(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.equal(reached, true, "the harvest was reached");
  assert.ok(view.decision, "C054's optional field-phase exchange decision was not offered");
  assert.equal(view.decision.type, "spend_resource");
  assert.equal(view.decision.source_card, "C054");
  await page.reload();
  await page.waitForFunction(() => state?.decision?.type === "spend_resource" && !busy);
  const before = view.public.players[0].supply;
  const meals = view.feeding_hints.owed_food;
  const [response] = await Promise.all([
    page.waitForResponse(r => new URL(r.url()).pathname === "/api/decision" && r.request().method() === "POST"),
    page.locator("#spendResourceOption_0").click(),
  ]);
  assert.equal(response.ok(), true, await response.text());
  view = await response.json();
  assert.equal(view.decision, null, "the C054 decision is settled");
  view = await finishHarvest(api, view);
  assert.equal(view.public.players[0].supply.food, before.food - meals + 5, "C054 grants 5 food");
  assert.equal(view.public.players[0].supply.grain, before.grain - 1, "1 grain is paid");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C054"));
  });
  assert.deepEqual(errors, []);
});
