"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch24.cjs");

const owner = view => view.public.players[0];
const setupIds = ["E2E_SETUP_E081_A", "E2E_SETUP_E081_B", "E2E_SETUP_E081_C"];

// E081 錬金術師の研究室 (Alchemists Lab): free minor improvement, prerequisite 3
// occupations, 1 printed point. It becomes an action space for all players: the
// user gains 1 of each building resource type already in stock.
test("E081: the card becomes a shared action space paying one of each stocked resource", {
  timeout: 300000,
  todo: "Web の workFields がカードアクションスペース alchemists_lab を未対応として例外を出し、操作フォームが表示されない",
}, async t => {
  const definitions = Object.fromEntries(setupIds.map(id => [id, richOccupation(id)]));
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E081", ...setupIds],
    definitions,
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes(setupIds[0]),
    idle, 400);
  for (const id of setupIds) {
    view = await driveUntil(api, view,
      v => v.legal.includes("lessons") && v.public.active_player === 0 &&
        !v.decision && !v.harvest && v.hand.includes(id),
      idle, 700);
    view = await playOccupation(ctx, id);
  }
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E081"),
    idle, 700);
  view = await playMinor(ctx, "E081");
  assert.ok(owner(view).played_cards.includes("E081"));
  assert.equal(view.standings.scores[0].categories.cards, 1, "printed 1 point");

  view = await driveUntil(api, view,
    v => v.legal.includes("alchemists_lab") && v.public.active_player === 0 &&
      !v.decision && !v.harvest,
    idle, 700);
  const before = {...owner(view).supply};
  const stock = view.public.players[0].supply;
  const expected = ["wood", "clay", "reed", "stone"].filter(good => (stock[good] ?? 0) > 0);
  assert.ok(expected.length >= 1, "at least one building resource type is in stock");
  await ctx.reload();
  await ctx.openSpace("alchemists_lab");
  const acted = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(acted.ok, true, acted.text);
  for (const good of expected) {
    assert.equal(owner(acted.view).supply[good], before[good] + 1,
      `gains 1 ${good} because the type is in stock`);
  }
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E081"));
  });
  assert.deepEqual(errors, []);
});
