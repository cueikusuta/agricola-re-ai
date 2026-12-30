"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {
  drive, idleAction, playMinor, playOccupation, roomCount, saveReload, start,
} = require("./support/verify-b-batch.cjs");

test("B010: Caravan pays wood and food, houses one person, and enables family growth without a new room", {
  timeout: 150000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B010", {wood: 3, food: 3});
  const ctx = await start(t, {cardIds: ["B010", "E2E_SETUP_B010"], definitions: {E2E_SETUP_B010: setup}});
  const {page, errors, api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B010");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  const before = view.public.players[0];
  view = await playMinor(ctx, "B010");
  const after = view.public.players[0];
  assert.equal(after.supply.wood, before.supply.wood - 3, "3 wood cost");
  assert.equal(after.supply.food, before.supply.food - 3, "3 food cost");
  assert.ok(after.played_cards.includes("B010"));
  assert.equal(roomCount(after), 2, "only the starting rooms exist, so B010 supplies the housing");

  view = await drive(api, view,
    v => v.legal.includes("family_growth_with_room") && !v.decision, v => idleAction(v), 220);
  await ctx.reload();
  await ctx.openSpace("family_growth_with_room");
  const grown = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(grown.ok, true, grown.text);
  const afterGrowth = grown.view.public.players[0];
  assert.equal(afterGrowth.family, 3, "the 1-person housing space allows family growth");
  assert.equal(afterGrowth.newborns, 1, "the newborn joins next round");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].family, 3);
    assert.ok(loaded.public.players[0].played_cards.includes("B010"));
  });
  assert.deepEqual(errors, []);
});
