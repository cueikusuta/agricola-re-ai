"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {
  drive, idleAction, playMinor, playOccupation, revealActionButton, saveReload, start,
} = require("./support/verify-b-batch.cjs");

test("B023: Final Scenario makes the round-14 action space available early and lets its owner use it", {
  timeout: 150000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B023", {wood: 10, clay: 6, reed: 6, stone: 6});
  const ctx = await start(t, {cardIds: ["B023", "E2E_SETUP_B023"], definitions: {E2E_SETUP_B023: setup}});
  const {page, errors, api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B023");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "B023");
  assert.ok(view.public.round < 14, "the card is played before round 14");
  assert.ok(view.public.players[0].played_cards.includes("B023"));
  assert.ok(view.available.includes("farm_redevelopment"),
    "the round-14 action space (改築・柵) is revealed early to its owner");

  await ctx.reload();
  const button = await revealActionButton(ctx, "farm_redevelopment");
  assert.ok(button, "the early round-14 action space is shown on the action board");
  assert.equal(await button.isVisible(), true);
  await button.click();
  await page.locator("#editor").waitFor({state: "visible"});
  const before = view.public.players[0];
  assert.equal(before.house, "wood");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(after.house, "clay", "the owner renovates using the early round-14 action space");
  assert.equal(after.supply.clay, before.supply.clay - 2, "2 clay renovation cost");
  assert.equal(after.supply.reed, before.supply.reed - 1, "1 reed renovation cost");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B023"));
    assert.equal(loaded.public.players[0].house, "clay");
  });
  assert.deepEqual(errors, []);
});
