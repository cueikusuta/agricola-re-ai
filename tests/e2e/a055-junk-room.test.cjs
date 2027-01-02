"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation} = require("./support/verify.cjs");

test("A055: Junk Room gains 1 food when an improvement including itself is played", {
  timeout: 120000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A055", {wood: 2, clay: 2});
  const second = {
    id: "E2E_SECOND_MINOR", kind: "minor_improvement", cost: [], points: 0, effects: [],
  };
  const ctx = await prepare(t, ["A055", setup, second], ["A055", "E2E_SETUP_A055", "E2E_SECOND_MINOR"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_A055");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const before = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("A055");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(after.supply.wood, before.supply.wood - 1);
  assert.equal(after.supply.clay, before.supply.clay - 1);
  assert.equal(after.supply.food, before.supply.food + 1,
    "A055 itself triggers the 1-food gain");

  view = await advanceUntil(api, played.view,
    v => v.legal.includes("meeting_place") && !v.decision, 200);
  await reload();
  const beforeSecond = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E2E_SECOND_MINOR");
  const secondPlayed = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(secondPlayed.ok, true, secondPlayed.text);
  assert.equal(secondPlayed.view.public.players[0].supply.food, beforeSecond.supply.food + 1,
    "a later minor improvement also grants 1 food");
  assert.deepEqual(errors, []);
});
