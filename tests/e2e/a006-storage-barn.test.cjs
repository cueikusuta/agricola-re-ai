"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, leftNeighborHand, playOccupation: playOccupationUi, saveReload, start} = require("./support/verify-batch2.cjs");

test("A006: Storage Barn gains the matching good for each owned improvement and passes left", {
  timeout: 150000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A006", {stone: 8, wood: 8, clay: 8, reed: 8, food: 8});
  const ctx = await start(t, {cardIds: ["A006", "E2E_SETUP_A006"], definitions: {E2E_SETUP_A006: setup}});
  const {page, errors, api, reload} = ctx;
  let view = await playOccupationUi(ctx, "E2E_SETUP_A006");
  view = await drive(api, view,
    v => v.legal.includes("major_improvement") && !v.decision, v => idleAction(v));
  await reload();
  await ctx.openSpace("major_improvement");
  await page.locator("#buyKind").selectOption("major");
  await page.locator("#buy").selectOption("well");
  const bought = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(bought.ok, true, bought.text);
  assert.ok(bought.view.public.players[0].improvements.includes("well"));
  view = await drive(api, bought.view, v => v.legal.includes("meeting_place") && !v.decision,
    v => idleAction(v));
  await reload();
  const before = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("A006");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(after.supply.stone, before.supply.stone + 1, "Well grants 1 stone");
  assert.equal(after.supply.wood, before.supply.wood, "no wood for a Well");
  assert.equal(after.played_cards.includes("A006"), false, "traveling minor passes left");
  const hand = await leftNeighborHand(ctx);
  assert.equal(hand.filter(id => id === "A006").length, 1, "the left neighbour's hand receives A006");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.stone, after.supply.stone);
    assert.equal(loaded.public.players[0].played_cards.includes("A006"), false);
  });
  assert.deepEqual(errors, []);
});
