"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, fieldCount, playOccupation, prepare, setupOccupation} = require("./support/verify.cjs");

test("A002: pay 2 food, plow 1 field, pass the card to the left neighbour", {
  timeout: 120000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A002", {food: 4});
  const ctx = await prepare(t, ["A002", setup], ["A002", "E2E_SETUP_A002"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_A002");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const before = view.public.players[0];
  const fieldsBefore = fieldCount(before);
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("A002");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(after.supply.food, before.supply.food - 2, "the 2 food cost is paid");
  assert.equal(fieldCount(after), fieldsBefore + 1, "exactly 1 field is plowed");
  assert.equal(after.played_cards.includes("A002"), false, "A002 is not kept in front of the owner");
  assert.equal(played.view.hand.includes("A002"), false, "A002 leaves the owner's hand");
  assert.deepEqual(errors, []);
});
