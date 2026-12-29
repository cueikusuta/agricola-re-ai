"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playMinor, playOccupation, start} = require("./support/verify-batch2.cjs");

// A060 東洋かまど: dealt as a minor improvement (registry deal_kind) and played
// after returning a Fireplace. Its printed anytime conversion "1 vegetable ->
// 4 food" is a single-rate AnytimeActionKind::Exchange enumerated with
// AnytimePayload::Quantity(1), which the Web free-action picker must list.
test("A060: Oriental Fireplace exposes its anytime vegetable -> 4 food conversion in the browser", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A060", {wood: 4, clay: 8, food: 12, vegetable: 2, grain: 2});
  const ctx = await start(t, {cardIds: ["A060", "E2E_SETUP_A060"], definitions: {E2E_SETUP_A060: setup}});
  const {page, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A060");
  view = await drive(api, view, v => v.legal.includes("major_improvement") && !v.decision, v => idleAction(v));
  view = await api("/api/play", {space: "major_improvement", detail: {Buy: {improvement: "fireplace2", instant_bake: 0}}});
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("A060");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.ok(played.view.public.players[0].played_cards.includes("A060"));
  assert.equal(played.view.public.players[0].improvements.includes("fireplace2"), false,
    "the owned Fireplace is returned as the play cost");
  await reload();
  const hints = await page.evaluate(() => state.free_action_hints);
  const exchange = (hints?.exchanges ?? []).find(item => item.CardAnytime?.card_id === "A060");
  assert.ok(exchange, "the browser must offer A060's anytime vegetable -> 4 food conversion");
});
