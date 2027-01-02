"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch24.cjs");

const owner = view => view.public.players[0];
const stableCount = view => owner(view).farm.filter(cell => cell.stable).length;

// E076 材木の山 (Lumber Pile): free minor improvement. On play, return up to 3
// stables from the farmyard to the supply, gaining 3 wood per returned stable.
test("E076: playing the card returns a stable for 3 wood", {
  timeout: 300000,
  todo: "Web の小改善フォームが OnPlayReturnStablesForGood の選択肢を表示せず、PlayMinorChoice を送れずに拒否される",
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E076", "E2E_SETUP_E076"],
    definitions: {E2E_SETUP_E076: richOccupation("E2E_SETUP_E076", [], {wood: 16})},
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E076"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E076");
  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && v.public.active_player === 0 &&
      !v.decision && !v.harvest &&
      (v.detail_hints?.farm_expansion?.stable_cells ?? []).length > 0,
    idle, 600);
  const stableCell = view.detail_hints.farm_expansion.stable_cells[0];
  view = await api("/api/play", {
    space: "farm_expansion",
    detail: {Build: {rooms: [], stables: [stableCell]}},
  });
  assert.equal(stableCount(view), 1, "one stable is available to return");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E076"),
    idle, 700);
  const woodBefore = owner(view).supply.wood;
  await ctx.reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E076");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, `play was accepted: ${played.text}`);
  assert.ok(owner(played.view).played_cards.includes("E076"));
  assert.equal(owner(played.view).supply.wood, woodBefore + 3,
    "returning the stable grants 3 wood");
  assert.equal(stableCount(played.view), 0, "the returned stable leaves the farm");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E076"));
  });
  assert.deepEqual(errors, []);
});
