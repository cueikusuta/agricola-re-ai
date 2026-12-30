"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, saveReload, start,
} = require("./support/verify-batch17.cjs");

// C162 turns the played card into an owner/visitor action space (ForestOwner).
// The engine lists it in `legal`, but the Web editor has no field set for
// forest_owner and throws "未対応アクション: forest_owner" on confirm.
test("C162: Forest Owner becomes an action space the owner can use for 4 wood", {
  timeout: 300000,
  todo: "Web のアクション編集に forest_owner の入力欄が無く、使用確定で「未対応アクション: forest_owner」になる",
}, async t => {
  const ctx = await start(t, {players: 4, cardIds: ["C162"]});
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("C162") && !v.decision,
    idle, 300);
  view = await playOccupation(ctx, "C162");
  assert.ok(view.public.players[0].played_cards.includes("C162"));
  view = await driveUntil(api, view,
    v => v.public.round >= 2 && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.legal.includes("forest_owner") && !v.decision,
    idle, 400);
  await ctx.reload();
  await ctx.openSpace("forest_owner");
  const before = view.public.players[0];
  const response = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(response.ok, true, response.text);
  const after = response.view.public.players[0];
  assert.equal(after.supply.wood - before.supply.wood, 4, "the owner gains 4 wood");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.wood, after.supply.wood);
  });
  assert.deepEqual(errors, []);
});
