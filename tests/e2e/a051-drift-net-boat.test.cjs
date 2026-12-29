"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation} = require("./support/verify.cjs");

test("A051: Drift-Net Boat gains 2 extra food on the Fishing space", {
  timeout: 120000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A051", {wood: 2, reed: 2});
  const ctx = await prepare(t, ["A051", setup], ["A051", "E2E_SETUP_A051"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_A051");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const beforePlay = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("A051");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const afterPlay = played.view.public.players[0];
  assert.equal(afterPlay.supply.wood, beforePlay.supply.wood - 1, "1 wood cost");
  assert.equal(afterPlay.supply.reed, beforePlay.supply.reed - 1, "1 reed cost");
  assert.ok(afterPlay.played_cards.includes("A051"));

  view = await advanceUntil(api, played.view, v => v.legal.includes("fishing") && !v.decision);
  await reload();
  const beforeFishing = view.public.players[0];
  await ctx.openSpace("fishing");
  const fished = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(fished.ok, true, fished.text);
  const afterFishing = fished.view.public.players[0];
  assert.equal(afterFishing.supply.food, beforeFishing.supply.food + 4,
    "Fishing's 2 food (base 1 + 1 on the pile) plus A051's extra 2 food");
  assert.deepEqual(errors, []);
});
