"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation} = require("./support/verify.cjs");

// Web failure: with Cottar in play, playing a minor improvement from Meeting Place
// returns HTTP 400 "action paused on a pending decision; apply cannot represent an
// interrupt — use apply_with_plans and Game::resolve_pending..." and never opens the
// wood/clay choice.  The engine's own test expects a ChooseGain pause after the cost.
test("E122: Cottar offers a wood or clay choice after a played improvement", {
  timeout: 120000,
}, async t => {
  const ctx = await prepare(t, ["E122", "E060"], ["E122", "E060"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await advanceUntil(api, ctx.view, v => v.legal.includes("lessons") && !v.decision);
  await reload();
  view = await playOccupation(api, page, ctx, "E122");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E060");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.equal(played.view.decision?.type, "choose_gain");
  const before = played.view.public.players[0].supply;
  const chosen = await ctx.uiPost("/api/decision", () => page.locator("#chooseGainOption_1").click());
  assert.equal(chosen.ok, true, chosen.text);
  const after = chosen.view.public.players[0].supply;
  assert.equal(after.clay, before.clay + 1);
  assert.equal(after.wood, before.wood);
  assert.deepEqual(errors, []);
});
