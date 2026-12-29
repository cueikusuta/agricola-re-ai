"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, saveReload} = require("./support/verify.cjs");

async function savedHands(page) {
  const response = await page.request.post(new URL("/api/save", page.url()).href, {data: {}});
  assert.equal(response.ok(), true);
  const {save_text} = await response.json();
  return JSON.parse(save_text).game.cards.hands;
}

test("E008: Farmers Market costs 2 food, gains 1 vegetable and passes to the left neighbour", {
  timeout: 120000,
}, async t => {
  const ctx = await prepare(t, ["E008"], ["E008"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  const view = await advanceUntil(api, ctx.view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const before = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E008");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(after.supply.food, before.supply.food - 2, "2 food cost");
  assert.equal(after.supply.vegetable, before.supply.vegetable + 1, "immediate 1 vegetable");
  assert.equal(after.played_cards.includes("E008"), false, "E008 passes to the left neighbour");
  assert.equal(played.view.hand.includes("E008"), false, "E008 leaves the owner's hand");
  const hands = await savedHands(page);
  assert.ok(hands[1].includes("E008"), "E008 is in the left neighbour's hand");
  assert.equal(hands[0].includes("E008"), false);
  await reload();
  const reloaded = await page.evaluate(() => state.public.players[0].supply);
  assert.deepEqual(reloaded, after.supply, "the state survives a reload");
  const preSave = await (await page.request.get(new URL("/api/state", page.url()).href)).json();
  const restored = await saveReload(page);
  assert.deepEqual(restored.view.public.players[0].supply, preSave.public.players[0].supply, "save -> load restores the supply");
  assert.deepEqual(errors, []);
});
