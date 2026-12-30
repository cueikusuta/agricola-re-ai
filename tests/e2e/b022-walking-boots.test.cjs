"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  advanceUntil, playMinor, readSavedGame, safeIdle, saveReload, start,
} = require("./support/verify-b-batch.cjs");

test("B022: Walking Boots gains 2 food, provides one temporary worker, and removes it at the next returning home", {
  timeout: 150000,
}, async t => {
  const ctx = await start(t, {cardIds: ["B022"]});
  const {page, errors} = ctx;
  const before = ctx.view.public.players[0];
  let view = await playMinor(ctx, "B022");
  let saved = await readSavedGame(ctx);
  const player = view.public.players[0];
  assert.equal(player.supply.food, before.supply.food + 2, "immediate 2 food");
  assert.ok(player.played_cards.includes("B022"));
  assert.deepEqual(saved.public.temporary_workers["0"], [["B022", "remove_from_game"]],
    "a temporary worker marked for removal is granted");
  assert.equal(view.public.work_quota[0], before.family + 1, "the temporary worker raises this round's quota");
  assert.ok(view.legal.length > 0, "the temporary worker can be placed this round");

  await ctx.reload();
  const space = ["forest", "clay_pit", "reed_bank", "fishing", "day_laborer", "grain_seeds", "farmland"]
    .find(id => view.legal.includes(id));
  assert.ok(space, "a legal space remains for the temporary worker");
  await ctx.openSpace(space);
  const placed = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(placed.ok, true, placed.text);
  assert.equal(placed.view.public.workers_placed[0], 2, "the temporary worker is placed like a family member");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.workers_placed[0], 2);
  });

  view = await advanceUntil(ctx, placed.view,
    v => v.public.round >= 2 && !v.decision, safeIdle, 160);
  assert.ok(view.public.round >= 2, "the round returned home");
  saved = await readSavedGame(ctx);
  assert.equal((saved.public.temporary_workers?.["0"] ?? []).length, 0,
    "the temporary worker is removed at the next returning-home phase");
  assert.equal(view.public.players[0].family, before.family, "the family size is unchanged");
  assert.deepEqual(errors, []);
});
