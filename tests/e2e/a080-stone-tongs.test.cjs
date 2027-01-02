"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation} = require("./support/verify.cjs");

test("A080: Stone Tongs adds 1 stone when a stone accumulation space is used", {
  timeout: 120000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A080", {wood: 2});
  const ctx = await prepare(t, ["A080", setup], ["A080", "E2E_SETUP_A080"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_A080");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("A080");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.ok(played.view.public.players[0].played_cards.includes("A080"));

  const STONE = ["western_quarry", "eastern_quarry"];
  view = await advanceUntil(api, played.view,
    v => STONE.some(space => v.legal.includes(space)) && !v.decision);
  await reload();
  const space = STONE.find(id => view.legal.includes(id));
  const before = view.public.players[0];
  await ctx.openSpace(space);
  const used = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(used.ok, true, used.text);
  assert.equal(used.view.public.players[0].supply.stone, before.supply.stone + 2,
    "quarry's 1 stone plus A080's extra 1 stone");
  assert.deepEqual(errors, []);
});
