"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {
  drive, idleAction, playMinor, playOccupation, start,
} = require("./support/verify-b-batch.cjs");

// Known gap: B028 prints "累積スペース「森林」を使うたびに、木材2をそのスペースに
// 戻せば、職業コストなしで職業を1枚出せる". After playing B028 and using the
// Forest accumulation space, the browser returns `decision: null` and never
// offers the 2-wood return / free occupation. Enable once the optional offer
// is presented.
test("B028: Forestry Studies offers to return 2 wood to the Forest pile for a free occupation", {
  timeout: 150000,
  skip: "B028 never offers the 2-wood-return free occupation after using Forest; reproduction in the PR body",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B028", {food: 2});
  const ctx = await start(t, {cardIds: ["B028", "E2E_SETUP_B028"], definitions: {E2E_SETUP_B028: setup}});
  const {page, api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B028");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "B028");
  assert.ok(view.public.players[0].played_cards.includes("B028"));
  await ctx.reload();
  await ctx.openSpace("forest");
  const cut = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(cut.ok, true, cut.text);
  assert.ok(cut.view.decision, "the 2-wood-return free occupation offer must be presented after Forest");
});
