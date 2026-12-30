"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, safe, setupOccupation, start,
} = require("./support/verify-batch7.cjs");
const {readGame} = require("./support/verify-batch10.cjs");

// B083 prints "at any time pay 1 clay to take the top item". Once the farm
// can house the top sheep, the Web offers the anytime take among its free
// actions.
test("B083: Muddy Puddles loads the pile and offers the anytime 1-clay top-item take", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B083", {wood: 4, clay: 4, food: 10});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B083", "E2E_SETUP_B083"],
    definitions: {E2E_SETUP_B083: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B083");
  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && v.public.workers_placed[0] === 0 &&
      !v.decision && !v.harvest, safe);
  const stableCell = view.public.players[0].farm.findIndex(cell => cell.tile === "Empty");
  assert.ok(stableCell >= 0, "an empty cell is available for the stable");
  view = await api("/api/play", {
    space: "farm_expansion",
    detail: {Build: {rooms: [], stables: [stableCell]}},
  });
  assert.equal(view.public.players[0].farm[stableCell].stable, true,
    "the stable houses the top sheep");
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
