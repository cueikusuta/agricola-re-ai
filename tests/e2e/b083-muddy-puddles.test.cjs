"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, safe, setupOccupation, start,
} = require("./support/verify-batch7.cjs");
const {readGame} = require("./support/verify-batch10.cjs");

// Known gap: B083 prints "at any time pay 1 clay to take the top item", but
// the Web filters its Anytime TakeTopFromCardStack out of the free-action
// exchanges list, so the player has no control to take the top item.
test("B083: Muddy Puddles loads the pile and offers the anytime 1-clay top-item take", {
  timeout: 180000,
  todo: "B083's anytime card-stack take is not presented in the Web UI",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B083", {clay: 4, food: 10});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B083", "E2E_SETUP_B083"],
    definitions: {E2E_SETUP_B083: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B083");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  view = await playMinor(ctx, "B083");
  assert.ok(view.public.players[0].played_cards.includes("B083"));
  const game = await readGame(ctx);
  const rawStacks = game.public.card_stacks ?? {};
  const stack = Object.entries(rawStacks).find(([key]) => key.endsWith("B083"))?.[1];
  assert.ok(stack, `the pile is loaded on B083 (stacks: ${JSON.stringify(rawStacks).slice(0, 200)})`);
  const items = stack.items;
  assert.equal(items.length, 5, "five items are stacked bottom to top");

  await ctx.reload();
  const hints = await page.evaluate(() => state.free_action_hints ?? {});
  const exchanges = hints.exchanges ?? [];
  assert.ok(exchanges.some(item => JSON.stringify(item).includes("B083")),
    "the browser must offer B083's anytime take-top action");
  assert.deepEqual(errors, []);
});
