"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation, saveReload} = require("./support/verify.cjs");

async function savedHands(page) {
  const response = await page.request.post(new URL("/api/save", page.url()).href, {data: {}});
  assert.equal(response.ok(), true);
  const {save_text} = await response.json();
  return JSON.parse(save_text).game.cards.hands;
}

test("E007: Pumpernickel costs 1 grain, gains 4 food and passes to the left neighbour", {
  timeout: 120000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_E007", {grain: 1});
  const ctx = await prepare(t, ["E007", setup], ["E007", "E2E_SETUP_E007"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_E007");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const before = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E007");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(after.supply.grain, before.supply.grain - 1, "1 grain cost");
  assert.equal(after.supply.food, before.supply.food + 4, "immediate 4 food");
  assert.equal(after.played_cards.includes("E007"), false, "E007 passes to the left neighbour");
  assert.equal(played.view.hand.includes("E007"), false, "E007 leaves the owner's hand");
  const hands = await savedHands(page);
  assert.ok(hands[1].includes("E007"), "E007 is in the left neighbour's hand");
  assert.equal(hands[0].includes("E007"), false);
  await reload();
  const reloaded = await page.evaluate(() => state.public.players[0].supply);
  assert.deepEqual(reloaded, after.supply, "the state survives a reload");
  const preSave = await (await page.request.get(new URL("/api/state", page.url()).href)).json();
  const restored = await saveReload(page);
  assert.deepEqual(restored.view.public.players[0].supply, preSave.public.players[0].supply, "save -> load restores the supply");
  assert.deepEqual(errors, []);
});
