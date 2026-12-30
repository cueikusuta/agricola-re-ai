"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation, saveReload} = require("./support/verify.cjs");

test("E045: Fruit Ladder places 1 food on every remaining even round", {
  timeout: 120000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_E045", {wood: 2});
  const ctx = await prepare(t, ["E045", setup], ["E045", "E2E_SETUP_E045"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_E045");
  view = await advanceUntil(api, view,
    v => v.public.round >= 3 && v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const round = view.public.round;
  const before = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E045");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.equal(played.view.public.players[0].supply.wood, before.supply.wood - 2, "2 wood cost");
  const deliveries = played.view.public.players[0].round_space_deliveries ?? {};
  for (let r = round + 1; r <= 14; r++) {
    const entries = (deliveries[r] ?? []).filter(entry => entry.card_id === "E045");
    if (r % 2 === 0) {
      assert.equal(entries.length, 1, `remaining even round ${r} should receive the E045 food`);
      assert.deepEqual(entries[0].payload, {good: {good: "food", amount: 1}});
    } else {
      assert.equal(entries.length, 0, `odd round ${r} should not receive E045 food`);
    }
  }
  const preSave = await (await page.request.get(new URL("/api/state", page.url()).href)).json();
  const restored = await saveReload(page);
  assert.deepEqual(restored.view.public.players[0].supply, preSave.public.players[0].supply, "save -> load restores the supply");
  assert.deepEqual(errors, []);
});
