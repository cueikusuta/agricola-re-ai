"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {
  drive, idleAction, playMinor, playOccupation, readSavedGame, saveReload, start,
} = require("./support/verify-b-batch.cjs");

test("B030: Wood Palisades pays 2 wood for a perimeter fence edge and scores 1 bonus point per substitution", {
  timeout: 150000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B030", {wood: 8, food: 1});
  const ctx = await start(t, {cardIds: ["B030", "E2E_SETUP_B030"], definitions: {E2E_SETUP_B030: setup}});
  const {page, errors, api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B030");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "B030");
  assert.ok(view.public.players[0].played_cards.includes("B030"));
  const flags = await readSavedGame(ctx);
  assert.equal(flags.public.players[0].palisade_perimeter_fences, true);

  view = await drive(api, view, v => v.legal.includes("fencing") && !v.decision, v => idleAction(v), 200);
  const before = view.public.players[0];
  assert.equal(before.supply.wood, 8);
  await ctx.reload();
  await ctx.openSpace("fencing");
  await page.locator("#pastures").fill("1");
  await page.locator("#fenceAnimals").fill("");
  const built = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(built.ok, true, built.text);
  const after = built.view.public.players[0];
  assert.equal(after.pastures.length, 1, "the perimeter pasture is built");
  assert.equal(after.supply.wood, before.supply.wood - 5,
    "four fence edges plus +1 extra wood for the substituted perimeter edge");
  const saved = await readSavedGame(ctx);
  assert.equal(saved.public.players[0].perimeter_fence_wood_substitutions, 1,
    "one perimeter edge uses the 2-wood substitution");
  assert.equal(built.view.standings.scores[0].categories.card_bonus, 1,
    "each substituted perimeter edge scores 1 bonus point");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].pastures.length, 1);
    assert.equal(loaded.public.players[0].supply.wood, after.supply.wood);
  });
  assert.deepEqual(errors, []);
});
