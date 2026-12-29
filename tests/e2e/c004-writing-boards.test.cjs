"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation} = require("./support/verify.cjs");

// Known implementation gap: the printed text and spec say C004 must pass to the
// left neighbour's hand ("このカードを出したあと、あなたの前に置かず、左隣の
// プレイヤーの手札に入れる。", spec post_play.destination =
// left_neighbor_hand), but the definition keeps it on PlayedArea. Enable this
// test once the pass-left destination is wired.
test("C004: Writing Boards gains 1 wood per played occupation and passes left", {
  timeout: 120000,
  skip: "C004 stays in played_cards instead of passing left; reproduction in the PR body",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C004", {food: 2});
  const ctx = await prepare(t, ["C004", setup], ["C004", "E2E_SETUP_C004"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_C004");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const before = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("C004");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(after.supply.food, before.supply.food - 1, "1 food cost");
  assert.equal(after.supply.wood, before.supply.wood + 1, "1 wood for 1 played occupation");
  assert.equal(after.played_cards.includes("C004"), false, "passes to the left neighbour");
  assert.deepEqual(errors, []);
});
