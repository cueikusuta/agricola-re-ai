"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {
  drive, idleAction, playMinor, playOccupation, saveReload, start,
} = require("./support/verify-b-batch.cjs");

test("B024: Lasso lets the owner place two family members in a row when one goes to a livestock market", {
  timeout: 150000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B024", {reed: 1});
  const ctx = await start(t, {cardIds: ["B024", "E2E_SETUP_B024"], definitions: {E2E_SETUP_B024: setup}});
  const {page, errors, api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B024");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "B024");
  const owner = view.public.players[0];
  assert.equal(owner.supply.reed, 0, "1 reed printed cost");
  assert.ok(owner.played_cards.includes("B024"));
  assert.ok(view.free_action_hints?.b024_lasso, "the lasso declaration is offered as a free action");

  await ctx.reload();
  await page.locator("#free").click();
  await page.locator("#freeKind").selectOption("b024-lasso");
  const declared = await ctx.uiPost("/api/free", () => page.locator("#confirm").click());
  assert.equal(declared.ok, true, declared.text);
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B024"));
  });

  const round = declared.view.public.round;
  assert.equal(declared.view.public.workers_placed[0], 0, "the pair starts with two unplaced workers");
  const accumulated = declared.view.public.animal_accumulations?.sheep_market ?? 0;
  assert.ok(accumulated >= 1, "the sheep market offers at least one sheep");
  await ctx.reload();
  await ctx.openSpace("sheep_market");
  await page.locator("#pet").check();
  await page.locator("#discard").fill(String(accumulated - 1));
  const first = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(first.ok, true, first.text);
  assert.equal(first.view.public.active_player, 0, "the owner keeps the turn for the second placement");
  assert.equal(first.view.public.workers_placed[0], 1);
  assert.equal(first.view.public.round, round, "the round has not advanced between the two placements");
  assert.ok(first.view.legal.length > 0, "a second placement is still legal");

  const secondSpace = ["forest", "clay_pit", "reed_bank", "fishing", "day_laborer", "grain_seeds", "farmland"]
    .find(id => first.view.legal.includes(id));
  assert.ok(secondSpace, "a second space is available");
  await ctx.reload();
  await ctx.openSpace(secondSpace);
  const second = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(second.ok, true, second.text);
  assert.deepEqual(errors, []);
});
