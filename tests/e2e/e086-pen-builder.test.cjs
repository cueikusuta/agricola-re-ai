"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch24.cjs");

const owner = view => view.public.players[0];

// E086 檻作り (Pen Builder): occupation, free. At any time you may discard 1
// wood from your supply; this card then holds 2 animals per discarded wood
// (mixed species allowed).
test("E086: the free-action menu offers placing 1 wood on the card for animal capacity", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E086", "E2E_SETUP_E086"],
    definitions: {E2E_SETUP_E086: richOccupation("E2E_SETUP_E086")},
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E086"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E086");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E086"),
    idle, 700);
  view = await playOccupation(ctx, "E086");
  assert.ok(owner(view).played_cards.includes("E086"));
  const woodBefore = owner(view).supply.wood;

  await ctx.reload();
  await page.locator("#free").click();
  const options = await page.locator("#freeKind option").evaluateAll(els =>
    els.map(option => `${option.value}:${option.textContent}`));
  assert.ok(options.some(option => option.includes("E086")),
    `the free-action menu offers E086 (options: ${options.join(", ")})`);
  await page.locator("#freeKind").selectOption("e086-place-wood");
  const placed = await ctx.uiPost("/api/free", () => page.locator("#confirm").click());
  assert.equal(placed.ok, true, placed.text);
  assert.equal(owner(placed.view).supply.wood, woodBefore - 1, "1 wood leaves the supply");
  void saveReload;
  assert.deepEqual(errors, []);
});
