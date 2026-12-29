"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation} = require("./support/verify.cjs");

test("E164: Mountain Plowman gains 1 sheep when plowing a field", {
  timeout: 120000,
}, async t => {
  const ctx = await prepare(t, ["E164"], ["E164"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await advanceUntil(api, ctx.view, v => v.legal.includes("lessons") && !v.decision);
  await reload();
  const played = await playOccupation(api, page, ctx, "E164");
  assert.ok(played.public.players[0].played_cards.includes("E164"));

  view = await advanceUntil(api, played, v => v.legal.includes("farmland") && !v.decision);
  await reload();
  const sheepBefore = view.standings.scores[0].categories.sheep;
  await ctx.openSpace("farmland");
  await page.locator("#cell").fill("1");
  const plowed = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(plowed.ok, true, plowed.text);
  const sheepAfter = plowed.view.standings.scores[0].categories.sheep;
  assert.ok(sheepAfter > sheepBefore, `sheep category ${sheepBefore} -> ${sheepAfter}`);
  assert.deepEqual(errors, []);
});
